//! Language models behind one port: Ollama, OpenAI-compatible services, Anthropic, Gemini.
//!
//! A [`Connector`] makes a [`Model`] out of what the settings say. Each service has a `Dialect`; everything that
//! they have in common, such as making sense of an answer that is not quite JSON, is in `Speaker`. See
//! `docs/models.md`.

mod address;
mod anthropic;
mod connector;
mod family;
mod gemini;
mod http;
mod lenient;
mod manners;
mod ollama;
mod openai;
mod schema;
mod speaker;
mod trying;

use tactotum_core::ports::{Abilities, ModelError, Question};

pub use connector::{Connector, Offered};
pub use trying::{Tried, try_model};

#[cfg(doc)]
use tactotum_core::ports::Model;

/// What a model has said, before anybody has tried to make sense of it.
#[derive(Debug, Clone, Default)]
struct Said {
    text: String,
    tokens_read: u64,
    tokens_remembered: u64,
    tokens_written: u64,
    /// It had more to say than it was allowed to.
    cut_short: bool,
}

/// How one kind of service wants to be spoken to.
#[async_trait::async_trait]
trait Dialect: Send + Sync {
    /// Where the model is, for people: `Ollama`.
    fn who(&self) -> String;

    /// What the model can do, as far as it is known by now.
    fn abilities(&self) -> Abilities;

    /// Get the model ready and find out what it can do.
    async fn warm_up(&self) -> Result<(), ModelError>;

    /// Ask once. `reminder` is what was wrong with the last answer.
    async fn ask(&self, question: &Question, reminder: Option<&str>) -> Result<Said, ModelError>;

    /// Turn texts into vectors. `None` if the service cannot.
    async fn embed(&self, texts: &[String]) -> Option<Result<Vec<Vec<f32>>, ModelError>>;
}
