//! Everything that the service has told us, and what has to be asked when something changes.

use jiff::Timestamp;
use tactotum_core::{
    phone::Reach,
    run::{Run, RunId, Step},
    settings::Settings,
};
use tactotum_protocol::{
    Due, Failure, News, NotebookCard, PhoneCard, Question, Reply, Request, RunCard, SettingsCard, TaskCard,
};

use super::time::Now;

/// How many of the latest runs are remembered here. More than anybody has in a day.
pub const RUNS: u32 = 120;
/// How far ahead we look: until the end of tomorrow, wherever in the day we are.
pub const DAYS: u32 = 2;

/// How we stand with the service.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Connection {
    /// We are knocking, or starting it.
    #[default]
    Looking,
    /// It answers.
    Here,
    /// It is not there and cannot be started.
    Unreachable(Failure),
    /// It has ended because we asked it to.
    Ended,
}

/// A run that is still going on.
#[derive(Debug, Clone, PartialEq)]
pub struct Live {
    /// The run.
    pub run: Run,
    /// What it has done so far.
    pub steps: Vec<Step>,
    /// What it does at this moment.
    pub busy: String,
}

/// Everything that the service has told us. `None` is what we have not heard yet.
#[derive(Debug, Clone, Default)]
pub struct Known {
    /// How we stand with the service.
    pub connection: Connection,
    /// Which version it has.
    pub program: String,
    /// What time it is.
    pub now: Now,
    /// The phones that ADB knows.
    pub phones: Option<Vec<PhoneCard>>,
    /// What keeps things from working.
    pub problems: Vec<Failure>,
    /// What is running.
    pub live: Vec<Live>,
    /// What waits for an answer, the oldest first.
    pub questions: Vec<Question>,
    /// Nothing starts by itself.
    pub paused: bool,
    /// Until then, if somebody has said how long.
    pub paused_until: Option<Timestamp>,
    /// What went wrong and has not been looked at yet, the newest first.
    pub attention: Vec<Run>,
    /// What is due until the end of tomorrow.
    pub upcoming: Option<Vec<Due>>,
    /// All tasks.
    pub tasks: Option<Vec<TaskCard>>,
    /// The latest runs that are over, the newest first.
    pub runs: Option<Vec<Run>>,
    /// All notebooks.
    pub notebooks: Option<Vec<NotebookCard>>,
    /// The settings.
    pub settings: Option<SettingsCard>,
}

impl Known {
    /// The settings, or the usual ones as long as we have not heard.
    pub fn settings(&self) -> Settings {
        self.settings.as_ref().map(|card| card.settings.clone()).unwrap_or_default()
    }

    /// The task with this id.
    pub fn task(&self, id: &str) -> Option<&TaskCard> {
        self.tasks.iter().flatten().find(|card| card.task.id.0 == id)
    }

    /// The run with this id, if it is still going on.
    pub fn live(&self, id: &RunId) -> Option<&Live> {
        self.live.iter().find(|live| live.run.id == *id)
    }

    /// Whether something that is due then will not begin by itself, because everything is paused.
    pub fn is_paused_at(&self, at: Timestamp) -> bool {
        self.paused && self.paused_until.is_none_or(|until| at < until)
    }

    /// What a run does at this moment.
    pub fn busy_with(&self, live: &Live) -> String {
        if self.questions.iter().any(|question| question.run == live.run.id) {
            "Waiting for you".into()
        } else if live.busy.is_empty() {
            "Looking at the screen".into()
        } else {
            live.busy.clone()
        }
    }

    /// The phone that a run uses. A run that has only just begun may not know it yet, and then it is the one that is
    /// there.
    pub fn phone_of(&self, run: &Run) -> String {
        let there = || {
            let mut phones = self.phones.iter().flatten();
            phones.find(|card| card.phone.reach == Reach::Ready).map(|card| card.phone.id.0.clone())
        };
        Some(run.phone.0.clone()).filter(|phone| !phone.is_empty()).or_else(there).unwrap_or_default()
    }

    /// Takes in an answer that matters to everybody.
    pub fn learn(&mut self, reply: Reply) {
        match reply {
            Reply::Hello { program, .. } => self.program = program,
            Reply::Status(status) => {
                self.phones = Some(status.phones);
                self.problems = status.problems;
                self.live = status.running.into_iter().map(Live::from).collect();
                self.questions = status.questions;
                self.paused = status.paused;
                self.paused_until = status.paused_until;
                self.attention = status.attention;
            }
            Reply::Phones(phones) => self.phones = Some(phones),
            Reply::Tasks(tasks) => self.tasks = Some(tasks),
            Reply::Task(card) => {
                let tasks = self.tasks.get_or_insert_default();
                match tasks.iter_mut().find(|other| other.task.id == card.task.id) {
                    Some(place) => *place = *card,
                    None => tasks.push(*card),
                }
            }
            Reply::Upcoming(upcoming) => self.upcoming = Some(upcoming),
            Reply::Runs(runs) => {
                self.runs = Some(runs.into_iter().filter(|run| run.ended.is_some()).collect());
            }
            Reply::Notebooks(notebooks) => self.notebooks = Some(notebooks),
            Reply::Settings(settings) => self.settings = Some(*settings),
            _ => {}
        }
    }

    /// Takes in what has happened, and says what has to be asked now.
    pub fn hear(&mut self, news: News) -> Vec<Request> {
        match news {
            News::Phones(phones) => self.phones = Some(phones),
            News::Tasks => return vec![Request::Tasks, Request::Upcoming { days: DAYS }],
            // The handful of next ones is not all that we show.
            News::Next(_) => return vec![Request::Upcoming { days: DAYS }],
            News::Began(run) => {
                self.live.retain(|live| live.run.id != run.id);
                self.live.push(Live { run: *run, steps: Vec::new(), busy: String::new() });
            }
            News::Busy { run, what } => {
                if let Some(live) = self.live_mut(&run) {
                    live.busy = what;
                }
            }
            News::Step { run, step } => {
                if let Some(live) = self.live_mut(&run) {
                    // After a new connection we may hear of a step that the status has told us already.
                    live.steps.retain(|known| known.number != step.number);
                    live.steps.push(*step);
                    live.busy.clear();
                }
            }
            News::Asks(question) => {
                self.questions.retain(|other| other.run != question.run);
                self.questions.push(question);
            }
            News::Answered { run } => self.questions.retain(|question| question.run != run),
            News::Paused { paused, until } => (self.paused, self.paused_until) = (paused, until),
            News::Attention(runs) => self.attention = runs,
            News::Ended(run) => {
                self.live.retain(|live| live.run.id != run.id);
                self.questions.retain(|question| question.run != run.id);
                let runs = self.runs.get_or_insert_default();
                runs.retain(|other| other.id != run.id);
                runs.insert(0, *run);
            }
            News::Notebooks => return vec![Request::Notebooks],
            News::Settings => return vec![Request::Settings],
            News::Soon(_) | News::Saw { .. } | News::Problem(_) => {}
        }
        Vec::new()
    }

    fn live_mut(&mut self, id: &RunId) -> Option<&mut Live> {
        self.live.iter_mut().find(|live| live.run.id == *id)
    }
}

impl From<RunCard> for Live {
    fn from(card: RunCard) -> Self {
        Self { run: card.run, steps: card.steps, busy: String::new() }
    }
}
