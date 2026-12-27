//! What the pilot needs from the world: a phone and a model.

use std::time::Duration;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    guard::Cleared,
    phone::{App, Presence},
    screen::{Picture, Screen, Size},
};

/// What can go wrong with a phone.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PhoneError {
    /// Another window came to the front between looking and acting. Look again.
    #[error("the screen has changed since it was looked at")]
    ScreenChanged,
    /// The thing to be touched is gone.
    #[error("what was to be touched is no longer there")]
    Gone,
    /// The helper was told to keep its hands off this app.
    #[error("{0} deals with money and is not touched")]
    OutOfBounds(String),
    /// Somebody has touched the glass.
    #[error("somebody is using the phone")]
    TakenOver,
    /// The app is not there or cannot be opened.
    #[error("{0} cannot be opened")]
    NoSuchApp(String),
    /// The connection is lost.
    #[error("the phone cannot be reached: {0}")]
    Lost(String),
    /// Anything else, in words for people.
    #[error("{0}")]
    Other(String),
}

/// What came of waiting for the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Settled {
    /// Nothing has moved for a while.
    Quiet,
    /// Something keeps moving, such as a film or an advertisement. Go on regardless.
    StillMoving,
}

/// A phone, as the pilot sees it.
///
/// `device` has the real one, `testkit` a made-up one.
#[async_trait]
pub trait Phone: Send + Sync {
    /// What is on the screen now. Does not wait for anything to stand still.
    async fn look(&self) -> Result<Screen, PhoneError>;

    /// A picture whose longer side is at most `longest` pixels.
    async fn picture(&self, longest: u32) -> Result<Picture, PhoneError>;

    /// Do it, if the screen is still the one that it was meant for.
    async fn act(&self, intent: &Cleared) -> Result<(), PhoneError>;

    /// Wait until nothing has changed for `quiet`, but no longer than `limit`. A gesture counts as a change, since
    /// the screen follows it a moment later.
    async fn settle(&self, quiet: Duration, limit: Duration) -> Result<Settled, PhoneError>;

    /// The apps that can be opened.
    async fn apps(&self) -> Result<Vec<App>, PhoneError>;

    /// What the phone is doing.
    async fn presence(&self) -> Result<Presence, PhoneError>;
}

/// Who says something in a conversation with a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Speaker {
    /// We do.
    User,
    /// The model did.
    Assistant,
}

/// A part of what is said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    /// Words.
    Text(String),
    /// A picture, for models that can see.
    Picture(Picture),
}

/// One contribution to a conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// By whom.
    pub speaker: Speaker,
    /// What.
    pub parts: Vec<Part>,
}

/// A question to a model.
#[derive(Debug, Clone, PartialEq)]
pub struct Question {
    /// What never changes between questions of a kind. Kept apart, and first, so that services can remember it.
    pub instructions: String,
    /// The conversation so far, ending with us.
    pub messages: Vec<Message>,
    /// The JSON schema that the answer has to follow.
    pub schema: Value,
    /// The answer may not be longer than this many tokens.
    pub longest_answer: u32,
}

/// What a model has said, and what it took.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Answer {
    /// JSON according to the schema.
    pub value: Value,
    /// Tokens read.
    pub tokens_read: u64,
    /// Those of them that the service still knew, which is quicker and cheaper.
    pub tokens_remembered: u64,
    /// Tokens written.
    pub tokens_written: u64,
}

/// What a model can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Abilities {
    /// It understands pictures.
    pub sees: bool,
    /// How it says where something is in a picture.
    pub places: Places,
    /// How long the longer side of a picture may be. More is not looked at, or takes long. Zero: nobody knows.
    pub longest: u32,
    /// How many pixels a picture may have altogether. More makes the service shrink it, and places no longer
    /// fit. Zero: nobody knows.
    pub pixels: u32,
}

impl Abilities {
    /// How long the longer side of a picture of this screen should be.
    pub fn longest_side(&self, screen: Size) -> u32 {
        const USUAL: u32 = 1024;
        let longest = if self.longest == 0 { USUAL } else { self.longest };
        let (long, short) = (screen.width.max(screen.height).max(1), screen.width.min(screen.height).max(1));
        if self.pixels == 0 {
            return longest;
        }
        let fits = (f64::from(self.pixels) * f64::from(long) / f64::from(short)).sqrt();
        longest.min(fits as u32)
    }
}

/// How a model says where something is in a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Places {
    /// In thousandths of the width and the height.
    #[default]
    Thousandths,
    /// In pixels of the picture that it was given.
    Pixels,
}

impl Places {
    /// Translates what the model said into a place on the screen.
    pub fn on_screen(self, x: f64, y: f64, picture: Size, screen: Size) -> crate::screen::Point {
        let (width, height) = match self {
            Self::Thousandths => (1000.0, 1000.0),
            Self::Pixels => (f64::from(picture.width.max(1)), f64::from(picture.height.max(1))),
        };
        let place = |value: f64, of: f64, on: i32| {
            ((value / of * f64::from(on)).round() as i32).clamp(0, (on - 1).max(0))
        };
        crate::screen::Point { x: place(x, width, screen.width), y: place(y, height, screen.height) }
    }
}

/// What can go wrong with a model.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ModelError {
    /// Nobody answers at the address.
    #[error("{0} does not answer")]
    Unreachable(String),
    /// The key is missing or wrong.
    #[error("{0} does not accept the key")]
    NotAllowed(String),
    /// The service does not have this model, or it has not been downloaded.
    #[error("the model {0} is not there")]
    NoSuchModel(String),
    /// Asked too often. Try again after this time.
    #[error("the service wants us to wait")]
    Busy(Option<Duration>),
    /// It took too long.
    #[error("the model took too long")]
    TooSlow,
    /// The answer does not follow the schema, even after asking again.
    #[error("the model's answer makes no sense: {0}")]
    Nonsense(String),
    /// Anything else, in words for people.
    #[error("{0}")]
    Other(String),
}

/// A language model.
#[async_trait]
pub trait Model: Send + Sync {
    /// What it is called, for people: `qwen3-vl:8b on Ollama`.
    fn name(&self) -> String;

    /// What it can do.
    fn abilities(&self) -> Abilities;

    /// Get ready, so that the first question does not have to wait for the model to be loaded.
    async fn warm_up(&self) -> Result<(), ModelError>;

    /// Ask. Dropping the future stops the model.
    async fn ask(&self, question: &Question) -> Result<Answer, ModelError>;

    /// Turn texts into vectors, for searching by meaning. `None` if it cannot.
    async fn embed(&self, _texts: &[String]) -> Option<Result<Vec<Vec<f32>>, ModelError>> {
        None
    }
}
