//! Who is told what goes on during a run, and who can be asked.

use async_trait::async_trait;
use tactotum_core::{
    memory::JournalEntry,
    run::{Effort, Step},
};

/// What came of a question to the owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// It may be done, once.
    Yes,
    /// It must not be done.
    No,
    /// Nobody has answered in good time.
    Nobody,
}

/// Keeps a run company: is told what goes on, and answers questions. The service is one.
///
/// None of the methods that only tell something may take long; a run does not wait for the disk.
#[async_trait]
pub trait Company: Send + Sync {
    /// The run does something now that takes a moment, such as `Asking the model`.
    fn busy(&self, _what: &str) {}

    /// Step `number` comes next. Keep a picture of what is on the screen now if there is one at hand, such as the
    /// latest frame of the film, and say whether there was. [`Step::picture`] will say the same.
    fn before(&self, _number: u32) -> bool {
        false
    }

    /// A step has been done.
    fn step(&self, _step: &Step) {}

    /// What it has taken so far. Comes with every step and after every question to a model.
    fn effort(&self, _effort: Effort) {}

    /// The task may not do this alone. Ask its owner: `Tap “Send” in Messages`.
    async fn may(&self, _what: &str) -> Answer {
        Answer::Nobody
    }

    /// Everything is done, and what can be seen now is how it has ended. If pictures are kept, keep one. Nobody touches
    /// the phone before this returns, so it should be quick.
    async fn ended(&self) {}

    /// Search the journal of the notebook, the best matches first.
    async fn search(&self, _words: &str) -> Vec<JournalEntry> {
        Vec::new()
    }
}

/// Nobody is there, and nobody answers.
#[derive(Debug, Clone, Copy, Default)]
pub struct Alone;

impl Company for Alone {}
