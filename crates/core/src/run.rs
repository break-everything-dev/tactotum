//! What was done, for whoever wants to know afterwards.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::{
    phone::PhoneId,
    screen::{Point, Rect, Size},
    task::TaskId,
};

/// Names a run. Later runs have larger names.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RunId(pub String);

/// Who wanted a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// It was known from an earlier run.
    Route,
    /// The model decided.
    Model,
    /// A person or another program did.
    Hand,
}

/// One thing that was done.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    /// Counted from 1.
    pub number: u32,
    /// Since the beginning of the film, or of the run if there is none, in milliseconds.
    pub at_millis: u64,
    /// What was done, in words for people: `Tapped “Play”`.
    pub what: String,
    /// Why, in the words of the model, if it was asked.
    pub why: Option<String>,
    /// Who wanted it.
    pub source: Source,
    /// The app that was in front.
    pub package: String,
    /// Where the finger went.
    pub place: Option<Point>,
    /// What it touched.
    pub touched: Option<Rect>,
    /// How large the screen was, to find both in a picture of any size.
    #[serde(default)]
    pub screen: Size,
    /// How long it took to decide, in milliseconds.
    pub decided_millis: u64,
    /// How long it took until the screen had settled, in milliseconds.
    pub acted_millis: u64,
    /// There is a picture from just before.
    pub picture: bool,
}

/// How a run ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "why")]
pub enum Outcome {
    /// What was asked for is done. With one sentence about the result.
    Done(String),
    /// It could not be done.
    Failed(String),
    /// It came upon money and gave the phone back.
    Money(String),
    /// It needs a person: a captcha, a sign-in, something that it may not do alone.
    NeedsYou(String),
    /// It asked its owner, and they said no. So nothing has gone wrong.
    Declined(String),
    /// Somebody touched the phone or pressed stop.
    Stopped(String),
    /// It was not even begun, and why.
    Skipped(String),
}

impl Outcome {
    /// Its owner should hear of it, however late: something was not done that they were counting on.
    pub const fn wants_attention(&self) -> bool {
        match self {
            Self::Failed(_) | Self::Money(_) | Self::NeedsYou(_) | Self::Skipped(_) => true,
            Self::Done(_) | Self::Declined(_) | Self::Stopped(_) => false,
        }
    }
}

/// What it took.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Effort {
    /// How often a model was asked.
    pub questions: u32,
    /// Tokens read.
    pub tokens_read: u64,
    /// Tokens written.
    pub tokens_written: u64,
    /// Steps that came from the route.
    pub steps_known: u32,
    /// Steps that the model decided.
    pub steps_decided: u32,
}

/// A run, whether it is still going on or over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    /// Its name.
    pub id: RunId,
    /// The task, or `None` if it was wanted just once.
    pub task: Option<TaskId>,
    /// What people call it.
    pub title: String,
    /// The instructions as they were then.
    pub instructions: String,
    /// On which phone.
    pub phone: PhoneId,
    /// When it began.
    pub started: Timestamp,
    /// When it ended.
    pub ended: Option<Timestamp>,
    /// How it ended.
    pub outcome: Option<Outcome>,
    /// What it took.
    pub effort: Effort,
    /// There is a film.
    pub film: bool,
    /// Which models were asked, for people.
    pub models: Vec<String>,
}
