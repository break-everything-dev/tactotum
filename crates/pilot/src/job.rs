//! What there is to do, and what came of it.

use std::{sync::Arc, time::Duration};

use jiff::civil::DateTime;
use tactotum_core::{
    memory::{JournalEntry, Notebook},
    ports::Model,
    route::Route,
    run::{Effort, Outcome, Step},
    task::Allowed,
};

/// What there is to do.
#[derive(Debug, Clone)]
pub struct Job {
    /// What to do, in plain English.
    pub instructions: String,
    /// What the task may do.
    pub allowed: Allowed,
    /// How it was done before.
    pub route: Option<Route>,
    /// What is remembered of earlier runs. `None` if the task has no memory; then nothing is asked or written.
    pub memory: Option<Remembered>,
    /// The time where the owner is, since instructions may say "tomorrow".
    pub now: DateTime,
    /// Nobody was using the phone when this began: it was asleep. Apps are opened at their first page then, and not in
    /// the middle of what somebody has begun a moment ago.
    pub unattended: bool,
    /// When to give up.
    pub limits: Limits,
}

/// What a task remembers.
#[derive(Debug, Clone, Default)]
pub struct Remembered {
    /// The page, which may still be empty.
    pub notebook: Notebook,
    /// The last few entries of the journal, the newest first. The model can search the rest.
    pub journal: Vec<JournalEntry>,
}

/// When to give up.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// After this time.
    pub time: Duration,
    /// After this many steps.
    pub steps: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Self { time: Duration::from_mins(10), steps: 80 }
    }
}

/// Whom to ask. Without `decide`, only a known route can be walked.
#[derive(Clone, Default)]
pub struct Models {
    /// Decides about the next step.
    pub decide: Option<Arc<dyn Model>>,
    /// Looks at pictures, if `decide` cannot see.
    pub see: Option<Arc<dyn Model>>,
    /// Is asked when `decide` is stuck, and writes the memory.
    pub think: Option<Arc<dyn Model>>,
}

/// What came of a job.
#[derive(Debug, Clone)]
pub struct Report {
    /// How it ended.
    pub outcome: Outcome,
    /// Everything that was done. The same as what [`Company::step`](crate::Company::step) was told.
    pub steps: Vec<Step>,
    /// What it took.
    pub effort: Effort,
    /// What to do with the route.
    pub route: RouteNews,
    /// The new page of the notebook, if it has changed.
    pub notebook: Option<String>,
    /// The entry for the journal, if the task has a memory.
    pub journal: Option<String>,
    /// The names of the models that were asked, for people.
    pub models: Vec<String>,
}

/// What to do with the route of a task.
#[derive(Debug, Clone, PartialEq)]
pub enum RouteNews {
    /// Nothing. It is as it was, or there is still none.
    Same,
    /// Keep this one instead.
    Keep(Route),
    /// Forget it. It has led nowhere too often.
    Forget,
}
