//! What the service tells without being asked.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use tactotum_core::{
    phone::PhoneId,
    run::{Run, RunId, Step},
};

use crate::{Due, Failure, PhoneCard, Question};
#[cfg(doc)]
use crate::{Request, Status};

/// Something that has happened.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum News {
    /// Phones came or went, or a phone changed.
    Phones(Vec<PhoneCard>),
    /// Tasks have changed. Ask again.
    Tasks,
    /// What is due has changed.
    Next(Vec<Due>),
    /// A task is about to start.
    Soon(Due),
    /// A run has begun.
    Began(Box<Run>),
    /// A run does something at the moment, such as `Unlocking the phone` or `Asking the model`.
    Busy {
        /// Which run.
        run: RunId,
        /// What it does.
        what: String,
    },
    /// A run has done a step.
    Step {
        /// Which run.
        run: RunId,
        /// The step.
        step: Box<Step>,
    },
    /// A run wants to do something that it may not do alone. Answer with [`Request::Answer`].
    Asks(Question),
    /// A question needs no answer any more: somebody has given one, or the run is over.
    Answered {
        /// Which run had asked.
        run: RunId,
    },
    /// Nothing starts by itself any more, or things do again.
    Paused {
        /// Nothing does.
        paused: bool,
        /// Until then, if somebody has said how long.
        #[serde(default)]
        until: Option<Timestamp>,
    },
    /// Runs that went wrong, see [`Status::attention`], are more or fewer now.
    Attention(Vec<Run>),
    /// A person who shows how something is done, see [`Request::StartShowing`], has done a step.
    Saw {
        /// On which phone.
        phone: PhoneId,
        /// What they did, in words for people: `Tapped “Play”`.
        what: String,
    },
    /// A run is over.
    Ended(Box<Run>),
    /// Notebooks have changed. Ask again.
    Notebooks,
    /// The settings have changed. Ask again.
    Settings,
    /// Something that the owner should know, in words for people.
    Problem(Failure),
}
