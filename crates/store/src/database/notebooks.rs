//! Earlier versions of notebooks.

use jiff::Timestamp;
use rusqlite::params;
use tactotum_core::run::RunId;

use super::{Database, millis, timestamp};
use crate::StoreError;

/// How a notebook was at some time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotebookState {
    /// When it was written.
    pub at: Timestamp,
    /// By which run, or `None` if by hand.
    pub run: Option<RunId>,
    /// The page.
    pub text: String,
}

impl Database {
    /// Remembers what a notebook says now, unless that is what it said before.
    pub fn add_version(&self, name: &str, state: &NotebookState) -> Result<(), StoreError> {
        self.lock().execute(
            "INSERT INTO notebook_versions (name, at, run, text) SELECT ?1, ?2, ?3, ?4
             WHERE ?4 IS NOT (SELECT text FROM notebook_versions WHERE name = ?1 ORDER BY id DESC LIMIT 1)",
            params![name, millis(state.at), state.run.as_ref().map(|run| &run.0), state.text],
        )?;
        Ok(())
    }

    /// The versions of a notebook, the newest first. The first one is what it says now.
    pub fn versions(&self, name: &str) -> Result<Vec<NotebookState>, StoreError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(
            "SELECT at, run, text FROM notebook_versions WHERE name = ?1 ORDER BY id DESC LIMIT 200",
        )?;
        let rows = query.query_map([name], |row| {
            let run: Option<String> = row.get(1)?;
            Ok(NotebookState { at: timestamp(row.get(0)?), run: run.map(RunId), text: row.get(2)? })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Throws away versions that were replaced before this time. What a notebook says now always stays.
    pub fn forget_versions(&self, before: Timestamp) -> Result<(), StoreError> {
        self.lock().execute(
            "DELETE FROM notebook_versions WHERE EXISTS (
                 SELECT 1 FROM notebook_versions AS later
                 WHERE later.name = notebook_versions.name AND later.id > notebook_versions.id AND later.at < ?1
             )",
            [millis(before)],
        )?;
        Ok(())
    }

    /// Forgets the versions and the journal of a notebook.
    pub fn delete_notebook(&self, name: &str) -> Result<(), StoreError> {
        let mut connection = self.lock();
        let change = connection.transaction()?;
        change.execute("DELETE FROM notebook_versions WHERE name = ?1", [name])?;
        change.execute("DELETE FROM journal WHERE notebook = ?1", [name])?;
        change.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(at: &str, text: &str) -> NotebookState {
        NotebookState { at: at.parse().unwrap(), run: None, text: text.into() }
    }

    #[test]
    fn a_bad_page_can_be_undone_for_as_long_as_runs_are_kept() {
        let database = Database::in_memory().unwrap();
        for (day, text) in [("01", "one"), ("02", "two"), ("02", "two"), ("20", "three")] {
            database.add_version("plan", &state(&format!("2026-12-{day}T10:00:00Z"), text)).unwrap();
        }
        let texts = || -> Vec<String> {
            database.versions("plan").unwrap().into_iter().map(|version| version.text).collect()
        };
        assert_eq!(texts(), ["three", "two", "one"]);
        // "Two" was replaced on the 20th, so three days later it is still there.
        database.forget_versions("2026-12-18T00:00:00Z".parse().unwrap()).unwrap();
        assert_eq!(texts(), ["three", "two"]);
        database.forget_versions("2027-12-18T00:00:00Z".parse().unwrap()).unwrap();
        assert_eq!(texts(), ["three"]);
    }
}
