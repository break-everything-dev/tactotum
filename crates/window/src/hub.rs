//! What all pages share: the connection to the service, and what it has told us.
//!
//! The hub lives in the window's thread. Pages ask it, and listen to it; it never knows who they are.

use std::cell::{Cell, Ref, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use jiff::Timestamp;
use jiff::tz::TimeZone;
use tactotum_core::{run::RunId, settings::Settings};
use tactotum_protocol::{Call, Failure, Line, News, Reply, Request, Shown, VERSION};

use crate::client::{Client, Event};
use crate::model::known::{Connection, DAYS, Known, RUNS};
use crate::model::shell::say;
use crate::model::time::Now;
use crate::remembered::Remembered;

/// How often a service that has crashed is started again before we leave it to the owner.
const ATTEMPTS: u32 = 3;
/// How long it has to hold out for its earlier crashes to be forgotten.
const STEADY: Duration = Duration::from_secs(60);

/// What came of a request.
pub type Answer = Result<Reply, Failure>;
/// Hears it, in the window's thread.
type Hearer = Box<dyn FnOnce(&Hub, Answer)>;
/// Hears that something has happened, and says whether it wants to go on listening.
type Listener = Box<dyn Fn(&Happening) -> bool>;

/// What the hub tells everybody.
#[derive(Debug, Clone, PartialEq)]
pub enum Happening {
    /// Something is known that was not known before, or time has passed.
    Changed,
    /// The service is there, for the first time or again. Whoever has asked it something before has to ask again.
    Connected,
    /// Something is worth saying that belongs to no page in particular.
    Notice {
        /// What.
        words: String,
        /// It is about something that went wrong.
        trouble: bool,
    },
    /// The service has said something. Pages that keep more than [`Known`] does listen to this.
    News(News),
}

/// What all pages share.
pub struct Hub {
    client: RefCell<Client>,
    known: RefCell<Known>,
    remembered: RefCell<Remembered>,
    waiting: RefCell<HashMap<u64, Hearer>>,
    listeners: RefCell<Vec<Listener>>,
    last_id: Cell<u64>,
    attempts: Cell<u32>,
    connected: Cell<Option<Instant>>,
    /// Whether changed settings are on their way, and newer ones that wait until they have arrived.
    saving: Cell<bool>,
    waiting_settings: RefCell<Option<Settings>>,
    /// What somebody has shown, until the editor takes it.
    shown: RefCell<Option<Shown>>,
    /// The time stands still, for pictures and tests.
    frozen: Cell<Option<Timestamp>>,
}

thread_local! {
    static HUB: RefCell<Option<Rc<Hub>>> = const { RefCell::new(None) };
}

/// The hub, once [`open`] has made it. In a window's thread there is none without it.
pub fn hub() -> Rc<Hub> {
    HUB.with_borrow(Clone::clone).unwrap_or_else(|| {
        // Only a tool that shows a page by itself, such as a designer, gets here: nobody ever answers it.
        let nobody = || Err(Failure { what: String::new(), hint: None });
        open(Client::new(tactotum_protocol::address(), nobody, |_| ()), Remembered::default())
    })
}

/// Gives the hub its connection. There is one hub in a program and it stays the same, since some of its
/// listeners, such as the colours, live as long as the program; what it knew before is forgotten.
pub fn open(client: Client, remembered: Remembered) -> Rc<Hub> {
    let hub = HUB.with_borrow_mut(|place| {
        let new = || {
            Rc::new(Hub {
                client: RefCell::new(client.clone()),
                known: RefCell::default(),
                remembered: RefCell::default(),
                waiting: RefCell::default(),
                listeners: RefCell::default(),
                last_id: Cell::new(0),
                attempts: Cell::new(0),
                connected: Cell::new(None),
                saving: Cell::new(false),
                waiting_settings: RefCell::default(),
                shown: RefCell::default(),
                frozen: Cell::new(None),
            })
        };
        Rc::clone(place.get_or_insert_with(new))
    });
    hub.client.replace(client);
    hub.known.take();
    hub.remembered.replace(remembered);
    hub.waiting.take();
    hub.saving.set(false);
    hub.waiting_settings.take();
    hub.attempts.set(0);
    hub.look_at_the_clock();
    hub
}

impl Hub {
    /// What the service has told us.
    pub fn known(&self) -> Ref<'_, Known> {
        self.known.borrow()
    }

    /// What the window itself remembers.
    pub fn remembered(&self) -> Ref<'_, Remembered> {
        self.remembered.borrow()
    }

    /// Changes what the window itself remembers.
    pub fn remember(&self, change: impl FnOnce(&mut Remembered)) {
        change(&mut self.remembered.borrow_mut());
        if let Err(why) = self.remembered.borrow().save() {
            self.complain(&format!("The window could not write down what it should remember: {why}."));
        }
        self.tell(&Happening::Changed);
    }

    /// Calls the listener whenever something happens, until it returns `false`.
    pub fn listen(&self, listener: impl Fn(&Happening) -> bool + 'static) {
        self.listeners.borrow_mut().push(Box::new(listener));
    }

    fn tell(&self, happening: &Happening) {
        // Whoever hears of it only makes a note for later, so nobody is added while this goes round.
        self.listeners.borrow_mut().retain(|listener| listener(happening));
    }

    /// Says something that belongs to no page in particular.
    pub fn say(&self, words: &str) {
        self.tell(&Happening::Notice { words: words.to_owned(), trouble: false });
    }

    /// Says that something went wrong which belongs to no page in particular.
    pub fn complain(&self, words: &str) {
        self.tell(&Happening::Notice { words: words.to_owned(), trouble: true });
    }

    // ---- time ----

    /// Lets time pass, and says after how many milliseconds something on a page will read differently.
    pub fn tick(&self) -> i32 {
        self.look_at_the_clock();
        self.tell(&Happening::Changed);
        let known = self.known();
        let now = known.now.at;
        if !known.live.is_empty() {
            return 1000;
        }
        // Until the next full minute, and a little more, so that it has really begun.
        let into = now.as_millisecond().rem_euclid(60_000);
        i32::try_from(60_020 - into).unwrap_or(60_000)
    }

    fn look_at_the_clock(&self) {
        let zone = if self.frozen.get().is_some() { TimeZone::UTC } else { TimeZone::system() };
        let at = self.frozen.get().unwrap_or_else(Timestamp::now);
        self.known.borrow_mut().now = Now { at, zone };
    }

    /// Stops the time, so that pictures look the same every day.
    #[cfg(feature = "testing")]
    pub fn freeze(&self, at: Option<Timestamp>) {
        self.frozen.set(at);
        self.look_at_the_clock();
        self.tell(&Happening::Changed);
    }

    // ---- asking ----

    /// Whether everything that was asked has been answered.
    #[cfg(feature = "testing")]
    pub fn is_quiet(&self) -> bool {
        self.waiting.borrow().is_empty()
    }

    /// Asks the service, and calls `hear` with what it says.
    pub fn ask(&self, request: Request, hear: impl FnOnce(&Self, Answer) + 'static) {
        if self.known().connection != Connection::Here {
            let what = "Tactotum's service is not there at the moment.".into();
            return hear(self, Err(Failure { what, hint: None }));
        }
        let id = self.last_id.get() + 1;
        self.last_id.set(id);
        self.waiting.borrow_mut().insert(id, Box::new(hear));
        self.client.borrow().send(Call { id, request });
    }

    /// Asks for something that everybody may want to know, or has the service do something. What goes wrong
    /// is said to the owner.
    pub fn send(&self, request: Request) {
        self.ask(request, |hub, answer| match answer {
            Ok(reply) => hub.learn(reply),
            Err(why) => hub.complain(&say(&why)),
        });
    }

    /// Takes in an answer that matters to everybody.
    pub fn learn(&self, reply: Reply) {
        self.known.borrow_mut().learn(reply);
        self.tell(&Happening::Changed);
    }

    /// Lays down what somebody has shown, for the editor.
    pub fn lay_down(&self, shown: Shown) {
        self.shown.replace(Some(shown));
    }

    /// Takes it up. It is only there once.
    pub fn take_up(&self) -> Option<Shown> {
        self.shown.take()
    }

    /// A run has been thrown away.
    pub fn forget_run(&self, id: &RunId) {
        if let Some(runs) = &mut self.known.borrow_mut().runs {
            runs.retain(|run| run.id != *id);
        }
        self.tell(&Happening::Changed);
    }

    /// Changes the settings. It shows at once; if the service refuses, it jumps back.
    ///
    /// Of many changes in a row, such as those of a slider, only the first and the newest are sent.
    pub fn change_settings(&self, change: impl FnOnce(&mut Settings)) {
        let settings = {
            let mut known = self.known.borrow_mut();
            let Some(card) = known.settings.as_mut() else { return };
            let before = card.settings.clone();
            change(&mut card.settings);
            if card.settings == before {
                return;
            }
            card.settings.clone()
        };
        self.tell(&Happening::Changed);
        self.save(settings);
    }

    fn save(&self, settings: Settings) {
        if self.saving.replace(true) {
            self.waiting_settings.replace(Some(settings));
            return;
        }
        self.ask(Request::SaveSettings(Box::new(settings)), |hub, answer| {
            hub.saving.set(false);
            let next = hub.waiting_settings.take();
            if let Err(why) = answer {
                hub.complain(&say(&why));
            }
            match next {
                Some(settings) => hub.save(settings),
                None => hub.send(Request::Settings),
            }
        });
    }

    // ---- the service comes and goes ----

    /// Looks for the service, and starts it if need be.
    pub fn connect(&self) {
        self.known.borrow_mut().connection = Connection::Looking;
        self.tell(&Happening::Changed);
        self.client.borrow().connect();
    }

    /// The owner wants the service back.
    pub fn connect_again(&self) {
        self.attempts.set(0);
        self.connect();
    }

    /// Ends the service. It is not started again before somebody asks.
    pub fn quit(&self, done: impl FnOnce(&Self) + 'static) {
        self.ask(Request::Quit, |hub, _| {
            // Whether it has heard us or was gone already, there is nothing left to wait for.
            hub.known.borrow_mut().connection = Connection::Ended;
            done(hub);
        });
    }

    /// Takes in what the client has to say.
    pub fn handle(&self, event: Event) {
        match event {
            Event::Connected => self.greet(),
            Event::Said(line) => match *line {
                Line::Reply { id, result } => self.answer(id, result),
                Line::News(news) => self.hear(news),
            },
            Event::Lost => self.lost(),
            Event::Unreachable(why) => {
                self.known.borrow_mut().connection = Connection::Unreachable(why);
                self.tell(&Happening::Changed);
            }
        }
    }

    fn greet(&self) {
        self.connected.set(Some(Instant::now()));
        self.known.borrow_mut().connection = Connection::Here;
        self.ask(Request::Hello { version: VERSION }, |hub, answer| match answer {
            Ok(reply) => {
                hub.learn(reply);
                for request in [
                    Request::Subscribe,
                    Request::Settings,
                    Request::Tasks,
                    Request::Upcoming { days: DAYS },
                    Request::Runs { task: None, limit: RUNS, before: None },
                    Request::Notebooks,
                ] {
                    hub.send(request);
                }
                hub.tell(&Happening::Connected);
            }
            Err(why) => {
                hub.known.borrow_mut().connection = Connection::Unreachable(why);
                hub.tell(&Happening::Changed);
            }
        });
        self.tell(&Happening::Changed);
    }

    fn answer(&self, id: u64, answer: Answer) {
        // The borrow has to end before the hearer asks the next question.
        let hearer = self.waiting.borrow_mut().remove(&id);
        if let Some(hear) = hearer {
            hear(self, answer);
        }
    }

    fn hear(&self, news: News) {
        if news == News::Settings && self.saving.get() {
            // It is the echo of what we are changing, and our next change is newer.
            return;
        }
        if let News::Problem(why) = &news {
            self.complain(&say(why));
        }
        let questions = self.known.borrow_mut().hear(news.clone());
        for question in questions {
            self.send(question);
        }
        self.tell(&Happening::News(news));
        self.tell(&Happening::Changed);
    }

    fn lost(&self) {
        let waiting = std::mem::take(&mut *self.waiting.borrow_mut());
        self.saving.set(false);
        self.waiting_settings.take();
        let on_purpose = self.known().connection == Connection::Ended;
        if !on_purpose {
            // So that nobody asks again from within the loop below.
            self.known.borrow_mut().connection = Connection::Looking;
        }
        for (_, hear) in waiting {
            let what = "Tactotum's service has ended before it could answer.".into();
            hear(self, Err(Failure { what, hint: None }));
        }
        if on_purpose {
            return self.tell(&Happening::Changed);
        }
        let steady = self.connected.take().is_some_and(|since| since.elapsed() > STEADY);
        self.attempts.set(if steady { 1 } else { self.attempts.get() + 1 });
        if self.attempts.get() <= ATTEMPTS {
            self.connect();
        } else {
            self.known.borrow_mut().connection = Connection::Unreachable(Failure {
                what: "Tactotum's service keeps ending by itself.".into(),
                hint: Some("“tactotum service” in a terminal shows why.".into()),
            });
            self.tell(&Happening::Changed);
        }
    }
}
