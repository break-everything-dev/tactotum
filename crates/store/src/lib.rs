//! Everything on disk: tasks, runs, films, memory, routes, settings; secrets in the keyring.
//!
//! What people may read and change is text: a file for each [task](TaskFolder), one for each
//! [notebook](Notebooks), and the [settings](SettingsFile). Whatever they write there is left as it is, except for
//! what was changed. The rest is in one [database](Database), and films and pictures in a [folder](Films) for each
//! run. Nobody but their owner can read any of it.

mod database;
mod error;
mod files;
mod films;
mod folders;
mod notebooks;
mod settings;
mod tasks;

pub use database::{Database, Kept, Marks, NewEntry, NotebookState, Postponed, Refused};
pub use error::StoreError;
pub use films::{Films, RunFolder};
pub use folders::Folders;
pub use notebooks::Notebooks;
pub use settings::SettingsFile;
pub use tasks::{TaskFile, TaskFolder};
