//! The desk: knows how everything stands, and answers whoever asks.
//!
//! What it knows is behind one lock that is only ever held for a moment, never while something is waited for.

mod again;
mod attention;
mod cards;
mod drafts;
mod examine;
mod interpret;
mod memory;
mod phones;
mod requests;
mod runs;
mod settings;
mod showing;
mod tasks;
mod tidy;
mod unlocking;

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

pub use drafts::Caller;
use jiff::{SignedDuration, Timestamp};
use tactotum_core::phone::PhoneId;
use tactotum_core::run::{Run, RunId, Step};
use tactotum_core::schedule::{Misunderstood, Understood};
use tactotum_core::settings::Settings;
use tactotum_core::task::TaskId;
use tactotum_pilot::Stop;
use tactotum_protocol::{Due, Failure, News, Question};
use tactotum_store::TaskFile;
use tokio::sync::{Notify, broadcast, oneshot, watch};

use crate::agenda::{Agenda, Pause, Rules};
use crate::store::{Store, told};
use crate::world::World;

pub use memory::notebook_of;
pub use showing::Lessons;
pub use unlocking::StillLocked;

/// News that a client has not taken yet. One that is further behind is told to ask again.
const NEWS: usize = 1024;
/// How many of the next times are told without being asked.
const HANDFUL: usize = 8;

/// The desk.
pub struct Desk {
    pub world: World,
    pub store: Store,
    state: Mutex<State>,
    news: broadcast::Sender<News>,
    /// The agenda has changed, so the clock should look at it again.
    pub agenda_changed: Notify,
    /// Becomes true when the service is about to end.
    leaving: watch::Sender<bool>,
    /// One run at a time on each phone, in the order in which they came.
    queues: Mutex<HashMap<PhoneId, Arc<tokio::sync::Mutex<()>>>>,
    pub lessons: Lessons,
    looks: phones::Looks,
    limits: phones::Limits,
    unlocking: unlocking::Unlocking,
}

/// How everything stands.
#[derive(Default)]
pub struct State {
    pub settings: Settings,
    /// What is wrong with the file of the settings.
    pub settings_problem: Option<Failure>,
    pub tasks: BTreeMap<TaskId, KnownTask>,
    pub agenda: Agenda,
    pub running: BTreeMap<RunId, Running>,
}

/// A task and what its schedule means.
#[derive(Debug, Clone)]
pub struct KnownTask {
    pub file: TaskFile,
    /// `None` if there is no schedule.
    pub reading: Option<Result<Understood, Misunderstood>>,
}

/// A run that is going on, or waiting for its turn.
pub struct Running {
    pub run: Run,
    pub steps: Vec<Step>,
    pub stop: Stop,
    pub question: Option<(Question, oneshot::Sender<bool>)>,
}

impl Desk {
    /// Opens the desk with what is on disk.
    pub fn open(world: World, store: Store) -> Result<Arc<Self>, Failure> {
        let mut state = State::default();
        match store.settings.load() {
            Ok(settings) => state.settings = settings,
            Err(error) => state.settings_problem = Some(told(error)),
        }
        if let Some(until) = store.database.paused().map_err(told)? {
            state.agenda.pause(Pause { until });
        }
        let desk = Arc::new(Self {
            world,
            store,
            state: Mutex::new(state),
            news: broadcast::Sender::new(NEWS),
            agenda_changed: Notify::new(),
            leaving: watch::Sender::new(false),
            queues: Mutex::default(),
            lessons: Lessons::default(),
            looks: phones::Looks::default(),
            limits: phones::Limits::default(),
            unlocking: unlocking::Unlocking::default(),
        });
        desk.close_unfinished_runs()?;
        desk.read_tasks()?;
        Ok(desk)
    }

    /// How everything stands. Never keep it while waiting for something.
    pub fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Tells everybody.
    pub fn tell(&self, news: News) {
        // Nobody may be listening.
        let _ = self.news.send(news);
    }

    /// What is told from now on.
    pub fn listen(&self) -> broadcast::Receiver<News> {
        self.news.subscribe()
    }

    pub fn now(&self) -> Timestamp {
        self.world.clock.now()
    }

    /// What the owner has decided about the clock.
    pub fn rules(&self) -> Rules {
        let state = self.state();
        Rules {
            notice: SignedDuration::from_mins(i64::from(state.settings.notice_minutes)),
            late: SignedDuration::from_mins(i64::from(state.settings.late_minutes)),
        }
    }

    /// The next few times.
    pub fn next(&self) -> Vec<Due> {
        let (now, zone) = (self.now(), self.world.clock.zone());
        let week = now.checked_add(SignedDuration::from_hours(24 * 8)).unwrap_or(now);
        self.state().agenda.upcoming(week, &zone, HANDFUL)
    }

    /// To be called whenever the agenda was changed: writes the marks of these tasks down, tells everybody, and has
    /// the clock look again.
    pub fn agenda_has_changed(&self, tasks: &[TaskId]) -> Result<(), Failure> {
        let marks: Vec<_> = {
            let state = self.state();
            tasks.iter().map(|task| (task.clone(), state.agenda.marks(task).cloned())).collect()
        };
        for (task, marks) in marks {
            if let Some(marks) = marks {
                self.store.database.put_marks(&task, Some(&marks)).map_err(told)?;
            }
        }
        self.tell(News::Next(self.next()));
        if !tasks.is_empty() {
            // Their cards say when they start next.
            self.tell(News::Tasks);
        }
        self.agenda_changed.notify_one();
        Ok(())
    }

    /// The queue of a phone.
    pub fn queue(&self, phone: &PhoneId) -> Arc<tokio::sync::Mutex<()>> {
        let mut queues = self.queues.lock().unwrap_or_else(PoisonError::into_inner);
        queues.entry(phone.clone()).or_default().clone()
    }

    /// The service is about to end.
    pub fn leave(&self) {
        self.leaving.send_replace(true);
        for running in self.state().running.values() {
            running.stop.now("Tactotum was ended.");
        }
    }

    /// Waits until the service is about to end.
    pub async fn left(&self) {
        // The sender lives as long as the desk.
        let _ = self.leaving.subscribe().wait_for(|leaving| *leaving).await;
    }
}
