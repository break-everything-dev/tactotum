//! What the service and its clients say to each other.
//!
//! A client connects to a local socket, at [`address`], and sends one JSON object per line, a [`Call`]. The
//! service answers with one line for each, a [`Line::Reply`] with the same number, in any order. After
//! [`Request::Subscribe`] it also sends [`Line::News`] whenever something happens.
//!
//! [`Request::Mirror`] turns the connection into a stream of the phone's screen, see [`mirror`].

pub mod mirror;
mod news;
mod place;
mod reply;
mod request;

pub use news::News;
pub use place::{address, home, window_address};
pub use reply::{
    AppCard, Due, Finding, Health, ModelCard, NearbyPhone, NotebookCard, NotebookVersion, PhoneCard,
    Question, Reading, Reply, RunCard, SettingsCard, Shown, Status, TaskCard, Wish,
};
pub use request::{Request, Secret, Skip, UnlockCode};

use serde::{Deserialize, Serialize};
use tactotum_core::{
    phone::PhoneId,
    task::{Allowed, Memory, Task, TaskId},
};

/// Changes when an older client would misunderstand something.
pub const VERSION: u32 = 1;

/// A request with a number, to find the answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Call {
    /// Chosen by the client.
    pub id: u64,
    /// What it wants.
    pub request: Request,
}

/// One line from the service.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Line {
    /// The answer to a call.
    Reply {
        /// The number of the call.
        id: u64,
        /// The answer, or what went wrong.
        result: Result<Reply, Failure>,
    },
    /// Something has happened.
    News(News),
}

/// What went wrong, in words for people.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[error("{what}")]
pub struct Failure {
    /// What happened.
    pub what: String,
    /// What can be done about it.
    pub hint: Option<String>,
}

/// A task that is done just once, with everything else as usual.
pub fn just_once(instructions: &str, phone: Option<PhoneId>) -> Task {
    Task {
        id: TaskId::default(),
        title: String::new(),
        instructions: instructions.to_owned(),
        when: String::new(),
        enabled: true,
        phone,
        memory: Memory::Off,
        allowed: Allowed::default(),
        in_use: tactotum_core::task::WhenInUse::Run,
        minutes: 10,
        film: true,
        models: None,
    }
}
