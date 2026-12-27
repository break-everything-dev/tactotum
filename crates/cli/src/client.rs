//! The connection to the service, and starting it if it is not there.

use std::collections::VecDeque;
use std::io;
use std::process::Stdio;
use std::time::Duration;

use tactotum_protocol::{Call, Failure, Line, News, Reply, Request, VERSION, address};
use tokio::io::{AsyncBufReadExt as _, AsyncReadExt as _, AsyncWriteExt as _, BufReader};
use tokio::net::UnixStream;
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::process::{Child, Command};
use tokio::time::{Instant, sleep};
use zeroize::Zeroize as _;

use crate::unit;

/// How long the service may take to start, also if the one before has to give a phone back first.
const PATIENCE: Duration = Duration::from_secs(40);
/// How often to knock meanwhile.
const KNOCK: Duration = Duration::from_millis(50);

/// Why a command did not do what it should.
#[derive(Debug, thiserror::Error)]
pub enum Trouble {
    /// The service or we ourselves could not do it.
    #[error("{0}")]
    Failed(Failure),
    /// There is no service, and the command makes no sense without one.
    #[error("Tactotum is not running.")]
    NotRunning,
    /// A run has not done what was wanted. Everything has been said already.
    #[error("")]
    NotDone,
}

impl Trouble {
    /// Something that cannot be done, and what to do instead.
    pub fn new(what: impl Into<String>, hint: impl Into<Option<&'static str>>) -> Self {
        Self::Failed(Failure { what: what.into(), hint: hint.into().map(str::to_owned) })
    }
}

impl From<Failure> for Trouble {
    fn from(failure: Failure) -> Self {
        Self::Failed(failure)
    }
}

impl From<io::Error> for Trouble {
    fn from(error: io::Error) -> Self {
        Self::new(format!("{error}."), None)
    }
}

/// The line to the service.
pub struct Client {
    reading: BufReader<OwnedReadHalf>,
    writing: OwnedWriteHalf,
    asked: u64,
    /// What has arrived of the next line, in case nobody waited for its end.
    partial: Vec<u8>,
    /// News that came while something else was waited for.
    news: VecDeque<News>,
}

impl Client {
    /// Connects to the service that is running.
    pub async fn call() -> Result<Self, Trouble> {
        let stream = UnixStream::connect(address()).await.map_err(|_| Trouble::NotRunning)?;
        let (reading, writing) = stream.into_split();
        let mut client = Self {
            reading: BufReader::new(reading),
            writing,
            asked: 0,
            partial: Vec::new(),
            news: VecDeque::new(),
        };
        client.ask(Request::Hello { version: VERSION }).await?;
        Ok(client)
    }

    /// Connects to the service, and starts it in the background if there is none.
    pub async fn call_or_start() -> Result<Self, Trouble> {
        match Self::call().await {
            Err(Trouble::NotRunning) => {}
            result => return result,
        }
        let mut started = if unit::is_installed() && unit::start().await { None } else { Some(start()?) };
        let begun = Instant::now();
        loop {
            match Self::call().await {
                Err(Trouble::NotRunning) => {}
                result => return result,
            }
            if let Some(service) = &mut started
                && let Some(why) = last_words(service).await?
            {
                if !why.contains("running already") {
                    return Err(Trouble::new(why, None));
                }
                // Another command was quicker, or the one before is still giving a phone back.
                *service = start()?;
            }
            if begun.elapsed() > PATIENCE {
                return Err(Trouble::new(
                    "The service was started but does not answer.",
                    "Start “tactotum service” in another terminal to see what it says.",
                ));
            }
            sleep(KNOCK).await;
        }
    }

    /// Asks for something and waits for the answer.
    pub async fn ask(&mut self, request: Request) -> Result<Reply, Trouble> {
        let id = self.send(request).await?;
        loop {
            match self.hear().await? {
                Line::Reply { id: answered, result } if answered == id => {
                    return result.map_err(Trouble::Failed);
                }
                Line::Reply { .. } => {}
                Line::News(news) => self.news.push_back(news),
            }
        }
    }

    /// Asks for something without waiting. The answer is passed over.
    pub async fn send(&mut self, request: Request) -> Result<u64, Trouble> {
        self.asked += 1;
        let id = self.asked;
        let mut line = serde_json::to_vec(&Call { id, request }).map_err(|_| broken())?;
        line.push(b'\n');
        let sent = self.writing.write_all(&line).await;
        // There may have been a code or a key in it.
        line.zeroize();
        sent.map_err(|_| broken())?;
        Ok(id)
    }

    /// Waits for the next thing that happens. To be called after [`Request::Subscribe`]. May be dropped at any time.
    pub async fn next_news(&mut self) -> Result<News, Trouble> {
        loop {
            if let Some(news) = self.news.pop_front() {
                return Ok(news);
            }
            if let Line::News(news) = self.hear().await? {
                return Ok(news);
            }
        }
    }

    async fn hear(&mut self) -> Result<Line, Trouble> {
        self.reading.read_until(b'\n', &mut self.partial).await.map_err(|_| broken())?;
        if !self.partial.ends_with(b"\n") {
            return Err(broken());
        }
        let line = serde_json::from_slice(&self.partial);
        self.partial.clear();
        line.map_err(|_| {
            Trouble::new(
                "The service gave an answer that this program does not understand.",
                "Restart it: “tactotum service restart”.",
            )
        })
    }
}

fn broken() -> Trouble {
    Trouble::new("The service has ended.", None)
}

/// Starts ourselves once more, as the service, and leaves it to itself.
fn start() -> Result<Child, Trouble> {
    let program = std::env::current_exe()?;
    let mut command = Command::new(program);
    command.arg("service").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    // A group of its own, so that Ctrl+C in this terminal does not end it.
    command.process_group(0);
    command.spawn().map_err(|why| Trouble::new(format!("The service could not be started: {why}."), None))
}

/// What the service has said, if it has ended again already.
async fn last_words(service: &mut Child) -> Result<Option<String>, Trouble> {
    if service.try_wait()?.is_none() {
        return Ok(None);
    }
    let mut words = String::new();
    if let Some(stderr) = &mut service.stderr {
        stderr.read_to_string(&mut words).await?;
    }
    let words = words.trim();
    Ok(Some(if words.is_empty() { "The service could not be started.".to_owned() } else { words.to_owned() }))
}
