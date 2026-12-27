//! The pretend service as a server.

use std::io::{self, BufRead, BufReader, Write};
use std::net::Shutdown;
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use std::{fs, thread};

use base64::Engine as _;
use base64::prelude::BASE64_STANDARD;
use jiff::Timestamp;
use jiff::tz::TimeZone;
use tactotum_core::run::{Outcome, RunId};
use tactotum_protocol::mirror::{Header, Kind};
use tactotum_protocol::{Call, Line, News, Reply, Request, address, home};

use super::glass;
use super::made_up::{Scene, state};
use super::state::State;
use super::stories::Story;
use crate::model::time::Now;

/// A pretend service that listens where the real one would.
#[derive(Clone)]
pub struct Pretend {
    inside: Arc<Inside>,
}

struct Inside {
    state: Mutex<State>,
    /// Everybody who has said `Subscribe`.
    followers: Mutex<Vec<Arc<UnixStream>>>,
    /// Everybody.
    clients: Mutex<Vec<Arc<UnixStream>>>,
    /// What was asked for, in order.
    requests: Mutex<Vec<Request>>,
    closed: AtomicBool,
    /// Whether tasks go on by themselves. For tests and pictures they stand still.
    lively: bool,
}

/// The moment at which all pictures are taken.
pub fn moment() -> Timestamp {
    "2026-12-27T11:32:21Z".parse().unwrap_or(Timestamp::UNIX_EPOCH)
}

impl Pretend {
    /// Opens it. There must not be another service at the same address. With `lively`, it is as late as it is, and
    /// what runs goes on by itself.
    pub fn open(scene: Scene, lively: bool) -> io::Result<Self> {
        let address = address();
        if let Some(folder) = address.parent() {
            fs::create_dir_all(folder)?;
        }
        if address.exists() {
            fs::remove_file(&address)?;
        }
        let listener = UnixListener::bind(&address)?;
        let now = if lively {
            Now { at: Timestamp::now(), zone: TimeZone::system() }
        } else {
            Now { at: moment(), zone: TimeZone::UTC }
        };
        let service = Self {
            inside: Arc::new(Inside {
                state: Mutex::new(state(scene, &now)),
                followers: Mutex::default(),
                clients: Mutex::default(),
                requests: Mutex::default(),
                closed: AtomicBool::new(false),
                lively,
            }),
        };
        let house = service.clone();
        thread::spawn(move || {
            for client in listener.incoming().map_while(Result::ok) {
                if house.is_closed() {
                    break;
                }
                let (service, client) = (house.clone(), Arc::new(client));
                lock(&service.inside.clients).push(Arc::clone(&client));
                thread::spawn(move || service.serve(&client));
            }
        });
        Ok(service)
    }

    /// Ends it without a word, as a crash would.
    pub fn close(&self) {
        self.inside.closed.store(true, Ordering::SeqCst);
        // Nobody can knock any more. Whoever waits at the door is let go by the last knock.
        let _ = UnixStream::connect(address());
        let _ = fs::remove_file(address());
        lock(&self.inside.followers).clear();
        for client in lock(&self.inside.clients).drain(..) {
            // If it is closed already, all the better.
            let _ = client.shutdown(Shutdown::Both);
        }
    }

    /// Whether it has ended.
    pub fn is_closed(&self) -> bool {
        self.inside.closed.load(Ordering::SeqCst)
    }

    /// Tells everybody who follows.
    pub fn tell(&self, news: News) {
        let line = written(&Line::News(news));
        lock(&self.inside.followers).retain(|client| (&**client).write_all(&line).is_ok());
    }

    /// Changes how things are, without telling anybody.
    pub fn change<T>(&self, change: impl FnOnce(&mut State) -> T) -> T {
        change(&mut lock(&self.inside.state))
    }

    /// Everything that was asked for, one JSON object in each line.
    pub fn requests(&self) -> String {
        let requests = lock(&self.inside.requests);
        requests
            .iter()
            .filter_map(|request| serde_json::to_string(request).ok())
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn serve(&self, client: &Arc<UnixStream>) {
        for received in BufReader::new(&**client).lines().map_while(Result::ok) {
            if self.is_closed() {
                return;
            }
            let Ok(Call { id, request }) = serde_json::from_str::<Call>(&received) else { continue };
            lock(&self.inside.requests).push(request.clone());
            if request == Request::Subscribe {
                lock(&self.inside.followers).push(Arc::clone(client));
            }
            if let Request::Mirror { .. } = request {
                let _ = self.mirror(id, client);
                return;
            }
            let quits = request == Request::Quit;
            let (mut result, news) = match request {
                Request::StepPicture { run, step } => (Ok(self.picture(&run, step)), Vec::new()),
                request => lock(&self.inside.state).react(request),
            };
            if let Ok(Reply::Run(card)) = &mut result
                && card.run.title == "Evening lights"
            {
                // The others have only pictures, as if this film had been thrown away or never made.
                let film = home().join(format!("{}.mp4", card.run.id.0));
                card.film = glass::write_film(&film).map(|()| film.to_string_lossy().into_owned());
            }
            if (&**client).write_all(&written(&Line::Reply { id, result })).is_err() {
                return;
            }
            for news in news {
                let began = if let News::Began(run) = &news { Some(run.id.clone()) } else { None };
                self.tell(news);
                if let Some(run) = began.filter(|_| self.inside.lively) {
                    let service = self.clone();
                    thread::spawn(move || service.go_on(&run));
                }
            }
            if quits {
                return self.close();
            }
        }
    }

    /// What is done in this run, and how much of it has been done.
    fn story(&self, run: &RunId) -> (Story, usize) {
        let state = lock(&self.inside.state);
        let card = state.runs.iter().find(|card| card.run.id == *run);
        card.map_or((Story::Lights, 0), |card| (Story::of(&card.run.title), card.steps.len()))
    }

    fn picture(&self, run: &RunId, step: u32) -> Reply {
        let moment = self.story(run).0.moment(step);
        let bytes = moment.map(|moment| BASE64_STANDARD.encode(&moment.picture.bytes));
        Reply::Picture { jpeg: bytes.unwrap_or_default() }
    }

    /// Does the steps of a run, one after the other, at the pace of a real one.
    pub fn go_on(&self, run: &RunId) {
        let (story, done) = self.story(run);
        for step in story.steps().into_iter().skip(done) {
            thread::sleep(Duration::from_millis(900));
            let going_on = self.change(|state| {
                state.now.at = Timestamp::now();
                let card = state.runs.iter_mut().find(|card| card.run.id == *run && card.run.ended.is_none());
                card.map(|card| card.steps.push(step.clone())).is_some()
            });
            if !going_on || self.is_closed() {
                return;
            }
            self.tell(News::Step { run: run.clone(), step: Box::new(step) });
        }
        let ended = Outcome::Done(match story {
            Story::Meter => "Cold water 04812, warm water 02237. Both are written down.".into(),
            _ => "The lamp in the kitchen is lit.".into(),
        });
        for news in self.change(|state| state.end(run, ended)) {
            self.tell(news);
        }
    }

    /// Shows the made-up phone, a picture after the other.
    fn mirror(&self, id: u64, mut client: &UnixStream) -> io::Result<()> {
        client.write_all(&written(&Line::Reply { id, result: Ok(Reply::Done) }))?;
        if self.change(|state| state.asleep) {
            // A dark screen sends nothing. Here it stays dark, until somebody looks again.
            io::copy(&mut client, &mut io::sink())?;
            return Ok(());
        }
        // The phone as the task that is running has left it, or the last thing that somebody has looked at.
        let running = self.change(|state| {
            state.runs.iter().find(|card| card.run.ended.is_none()).map(|card| card.run.id.clone())
        });
        let (story, done) = running.map_or((Story::Lights, 2), |run| self.story(&run));
        for (place, picture) in
            story.moments().iter().map(|moment| &moment.picture).cycle().skip(done).enumerate()
        {
            let header = Header {
                kind: Kind::Jpeg,
                key: true,
                width: picture.size.width as u16,
                height: picture.size.height as u16,
                micros: place as u64 * 1_500_000,
                length: picture.bytes.len() as u32,
            };
            client.write_all(&header.to_bytes())?;
            client.write_all(&picture.bytes)?;
            if !self.inside.lively || self.is_closed() {
                // The picture stays until the other side hangs up.
                io::copy(&mut client, &mut io::sink())?;
                return Ok(());
            }
            thread::sleep(Duration::from_millis(1500));
        }
        Ok(())
    }
}

fn written(line: &Line) -> Vec<u8> {
    // Ending up empty would mean that the protocol cannot be written down, and its own tests see to that.
    let mut line = serde_json::to_vec(line).unwrap_or_default();
    line.push(b'\n');
    line
}

/// A pretend service goes on even if one of its threads has failed: the test will say what is wrong.
fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}
