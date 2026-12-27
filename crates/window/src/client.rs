//! The connection to the service.
//!
//! Two threads, and both sleep: one until there is something to send, the other until something comes in.
//! What comes in is told to a function that the owner brings along. The window's thread never waits.

use std::io::{self, BufRead, BufReader, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Weak};
use std::thread;
use std::time::{Duration, Instant};

use serde::Deserialize;
use tactotum_protocol::{Call, Failure, Line, Request, VERSION};

use crate::start::CannotStart;

/// How long a service may take to start before we give up on it.
const PATIENCE: Duration = Duration::from_secs(15);
/// How often we knock while it is starting.
const KNOCK: Duration = Duration::from_millis(60);

/// What has happened on the line.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// Somebody is there and listens.
    Connected,
    /// The service has said something.
    Said(Box<Line>),
    /// The line is dead. It was alive before.
    Lost,
    /// Nobody is there and nobody could be started.
    Unreachable(Failure),
}

/// Sends calls to the service and connects when told to.
#[derive(Debug, Clone)]
pub struct Client {
    orders: Sender<Order>,
}

#[derive(Debug)]
enum Order {
    Connect,
    Send(Box<Call>),
}

impl Client {
    /// A client that is not connected yet.
    ///
    /// `start` starts the service if nobody answers at `address`; `tell` hears what happens, on another
    /// thread.
    pub fn new(
        address: PathBuf,
        start: impl Fn() -> Result<(), CannotStart> + Send + 'static,
        tell: impl Fn(Event) + Clone + Send + 'static,
    ) -> Self {
        let (orders, waiting) = mpsc::channel();
        thread::spawn(move || deliver(&address, &start, &tell, &waiting));
        Self { orders }
    }

    /// Looks for the service, and starts it if it is not there.
    pub fn connect(&self) {
        self.order(Order::Connect);
    }

    /// Sends a call. Without a connection it is lost, and `Event::Lost` has said so.
    pub fn send(&self, call: Call) {
        self.order(Order::Send(Box::new(call)));
    }

    fn order(&self, order: Order) {
        // The other end only goes away together with the program.
        let _ = self.orders.send(order);
    }
}

fn deliver(
    address: &Path,
    start: &impl Fn() -> Result<(), CannotStart>,
    tell: &(impl Fn(Event) + Clone + Send + 'static),
    waiting: &Receiver<Order>,
) {
    // Whoever listens owns the line, so that nothing is left of it when the service has gone.
    let mut line: Weak<UnixStream> = Weak::new();
    for order in waiting {
        match order {
            Order::Connect => {
                // There is one line at a time; whoever still listens to an old one is let go.
                if let Some(old) = line.upgrade() {
                    let _ = old.shutdown(Shutdown::Both);
                }
                match reach(address, start) {
                    Ok(stream) => {
                        let stream = Arc::new(stream);
                        tell(Event::Connected);
                        line = Arc::downgrade(&stream);
                        let tell = tell.clone();
                        thread::spawn(move || {
                            listen(&stream, &tell);
                            drop(stream);
                            tell(Event::Lost);
                        });
                    }
                    Err(why) => tell(Event::Unreachable(why)),
                }
            }
            // If this fails, the thread that listens notices as well and says so.
            Order::Send(call) => {
                if let Some(stream) = line.upgrade() {
                    let _ = post(&stream, &call);
                }
            }
        }
    }
}

fn reach(address: &Path, start: &impl Fn() -> Result<(), CannotStart>) -> Result<UnixStream, Failure> {
    if let Ok(stream) = UnixStream::connect(address) {
        return Ok(stream);
    }
    start()?;
    let begun = Instant::now();
    loop {
        match UnixStream::connect(address) {
            Ok(stream) => return Ok(stream),
            Err(why) if begun.elapsed() > PATIENCE => {
                return Err(Failure {
                    what: format!("Tactotum's service was started but does not answer ({why})."),
                    hint: Some(
                        "Try again, or start “tactotum service” in a terminal to see what it says.".into(),
                    ),
                });
            }
            Err(_) => thread::sleep(KNOCK),
        }
    }
}

/// Writes a call as one line.
pub fn post(mut stream: &UnixStream, call: &Call) -> io::Result<()> {
    let mut line = serde_json::to_vec(call)?;
    line.push(b'\n');
    stream.write_all(&line)
}

/// Opens a line of its own for the moving image, and reads the answer to `request`. What follows are frames.
pub fn open_for_frames(address: &Path, request: Request) -> Result<BufReader<UnixStream>, Failure> {
    let lost = |why: io::Error| Failure { what: format!("The phone cannot be shown: {why}."), hint: None };
    let stream = UnixStream::connect(address).map_err(lost)?;
    let mut reader = BufReader::with_capacity(1 << 16, stream);
    for (id, request) in [Request::Hello { version: VERSION }, request].into_iter().enumerate() {
        post(reader.get_ref(), &Call { id: id as u64, request }).map_err(lost)?;
        let mut line = String::new();
        reader.read_line(&mut line).map_err(lost)?;
        match understand(&line) {
            Some(Line::Reply { result: Ok(_), .. }) => {}
            Some(Line::Reply { result: Err(why), .. }) => return Err(why),
            _ => return Err(newer()),
        }
    }
    Ok(reader)
}

fn listen(stream: &UnixStream, tell: &impl Fn(Event)) {
    for line in BufReader::new(stream).lines() {
        let Ok(line) = line else { return };
        if let Some(line) = understand(&line) {
            tell(Event::Said(Box::new(line)));
        }
    }
}

/// A line that we do not know comes from a service that is newer than we are. If it is an answer, somebody
/// is waiting for it and has to be told; news can be passed over.
fn understand(line: &str) -> Option<Line> {
    #[derive(Deserialize)]
    struct Answer {
        reply: Numbered,
    }
    #[derive(Deserialize)]
    struct Numbered {
        id: u64,
    }
    serde_json::from_str(line).ok().or_else(|| {
        let Answer { reply: Numbered { id } } = serde_json::from_str(line).ok()?;
        Some(Line::Reply { id, result: Err(newer()) })
    })
}

fn newer() -> Failure {
    Failure {
        what: "The service gave an answer that this window does not understand. One of the two is older."
            .into(),
        hint: Some("Quit Tactotum from the icon next to the clock, and start it again.".into()),
    }
}

#[cfg(test)]
mod tests {
    use tactotum_protocol::News;

    use super::*;

    #[test]
    fn whoever_waits_for_an_answer_we_do_not_know_is_told() {
        let answer = understand(r#"{"reply": {"id": 3, "result": {"Ok": {"something_new": 1}}}}"#);
        assert!(matches!(answer, Some(Line::Reply { id: 3, result: Err(_) })), "{answer:?}");
        assert_eq!(understand(r#"{"news": {"something_new": 1}}"#), None);
        assert_eq!(understand("nonsense"), None);
    }

    #[test]
    fn news_are_understood() {
        assert_eq!(understand(r#"{"news": "tasks"}"#), Some(Line::News(News::Tasks)));
    }
}
