//! What can go wrong with files, in words for people.

use std::io;
use std::path::{Path, PathBuf};

/// What can go wrong.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// There is no home folder, so there is nowhere to keep anything.
    #[error("there is no home folder to keep things in")]
    NoHome,
    /// A file or folder cannot be used.
    #[error("{} cannot be used: {why}", .path.display())]
    File {
        /// Which one.
        path: PathBuf,
        /// What the system says.
        why: io::Error,
    },
    /// Somebody could replace what is in it.
    #[error("everybody may write in {}, so nothing can be kept safely there", .0.display())]
    ForEverybody(PathBuf),
    /// The database refuses.
    #[error("the database cannot be used: {0}")]
    Database(#[from] rusqlite::Error),
    /// The database was written by a newer version.
    #[error("the database was written by a newer version of Tactotum")]
    TooNew,
    /// Something in the database cannot be read.
    #[error("something in the database cannot be read: {0}")]
    Unreadable(#[from] serde_json::Error),
    /// A file that a person has written has a mistake, so it is left alone.
    #[error("{file} has a mistake, so it was not changed: {what}")]
    Mistake {
        /// The name of the file.
        file: String,
        /// What is wrong.
        what: String,
    },
    /// This cannot be the name of a file.
    #[error("“{0}” cannot be used as a name")]
    BadName(String),
    /// There is no such thing.
    #[error("there is no {0}")]
    Missing(String),
}

impl StoreError {
    /// For `map_err`: something is wrong with this file.
    pub(crate) fn at(path: &Path) -> impl FnOnce(io::Error) -> Self {
        move |why| Self::File { path: path.to_owned(), why }
    }
}
