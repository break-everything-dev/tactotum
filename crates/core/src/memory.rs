//! What is remembered from one run to the next. See decision 4.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::run::RunId;

/// The present state of affairs, in Markdown. Small enough to be read whole.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Notebook {
    /// What it is called: the name of the task, or the one under which several share it.
    pub name: String,
    /// The page.
    pub text: String,
}

/// What happened in one run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalEntry {
    /// Which run.
    pub run: RunId,
    /// When.
    pub at: Timestamp,
    /// In a few sentences.
    pub text: String,
}
