//! What is remembered but not meant to be edited: runs and their steps, journals, earlier versions of notebooks,
//! routes, and what the clock has to know after a restart.

mod codes;
mod journal;
mod marks;
mod notebooks;
mod runs;

use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use jiff::Timestamp;
use rusqlite::Connection;

use crate::{StoreError, files};

pub use codes::Refused;
pub use journal::NewEntry;
pub use marks::{Marks, Postponed};
pub use notebooks::NotebookState;
pub use runs::Kept;

/// How the database came to be, step by step. What has been released is never changed, only added to.
const VERSIONS: &[&str] = &[include_str!("version_1.sql"), include_str!("version_2.sql")];

/// The database. All methods are quick, and may be called from anywhere.
pub struct Database(Mutex<Connection>);

impl std::fmt::Debug for Database {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Database")
    }
}

impl Database {
    /// Opens the database, and brings one of an older version up to date.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        // SQLite would make it readable for everybody, so it has to be there before.
        if !path.exists() {
            files::write(path, b"")?;
        }
        Self::with(Connection::open(path)?)
    }

    /// One that is forgotten when it is closed.
    pub fn in_memory() -> Result<Self, StoreError> {
        Self::with(Connection::open_in_memory()?)
    }

    fn with(mut connection: Connection) -> Result<Self, StoreError> {
        connection.busy_timeout(Duration::from_secs(5))?;
        connection.pragma_update(None, "journal_mode", "wal")?;
        // With a write-ahead log, a loss of power can cost the last moments but never the whole.
        connection.pragma_update(None, "synchronous", "normal")?;
        connection.pragma_update(None, "foreign_keys", true)?;
        let version: u32 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version as usize > VERSIONS.len() {
            return Err(StoreError::TooNew);
        }
        for (number, step) in (1_u32..).zip(VERSIONS).skip(version as usize) {
            let change = connection.transaction()?;
            change.execute_batch(step)?;
            change.pragma_update(None, "user_version", number)?;
            change.commit()?;
        }
        Ok(Self(Mutex::new(connection)))
    }

    /// Whoever has failed while holding it has left nothing half done: SQLite sees to that.
    fn lock(&self) -> MutexGuard<'_, Connection> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn millis(at: Timestamp) -> i64 {
    at.as_millisecond()
}

fn timestamp(millis: i64) -> Timestamp {
    Timestamp::from_millisecond(millis).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_database_of_a_newer_version_is_left_alone() {
        let home = tempfile::tempdir().unwrap();
        let path = home.path().join("x.sqlite");
        drop(Database::open(&path).unwrap());
        Connection::open(&path).unwrap().pragma_update(None, "user_version", 99).unwrap();
        assert!(matches!(Database::open(&path), Err(StoreError::TooNew)));
    }

    #[test]
    fn it_can_be_opened_again() {
        let home = tempfile::tempdir().unwrap();
        let path = home.path().join("x.sqlite");
        for _ in 0..2 {
            Database::open(&path).unwrap();
        }
    }
}
