//! Throwing away what is old, like logs that are rotated.

use jiff::{SignedDuration, Timestamp};
use tactotum_core::run::Outcome;
use tactotum_protocol::Failure;

use super::Desk;
use crate::store::told;

/// Films stop when there is less room than this on the disk, in bytes.
pub const LITTLE_ROOM: u64 = 500 * 1024 * 1024;

/// When a run is thrown away that ended at this time.
pub fn thrown_away_at(ended: Timestamp, days: u32) -> Option<Timestamp> {
    ended.checked_add(SignedDuration::from_hours(24 * i64::from(days))).ok()
}

impl Desk {
    /// Throws away runs, films, pictures and versions of notebooks whose time has come.
    pub fn tidy(&self) -> Result<(), Failure> {
        let days = i64::from(self.state().settings.keep_days);
        let Ok(before) = self.now().checked_sub(SignedDuration::from_hours(24 * days)) else { return Ok(()) };
        let old = self.store.database.old_runs(before).map_err(told)?;
        let some_are_gone = !old.is_empty();
        for run in old {
            // The folder first: if this is interrupted, the run is still there to try again.
            self.store.films.delete(&run).map_err(told)?;
            self.store.database.delete_run(&run).map_err(told)?;
        }
        for run in self.store.films.runs() {
            let going_on = self.state().running.contains_key(&run);
            if !going_on && self.store.database.run(&run).map_err(told)?.is_none() {
                self.store.films.delete(&run).map_err(told)?;
            }
        }
        if some_are_gone {
            self.attention_has_changed();
        }
        self.store.database.forget_versions(before).map_err(told)
    }

    /// Whether there is room for a film. If not, the oldest ones that are not kept make way first.
    pub fn has_room(&self) -> bool {
        let enough = || self.store.films.room().is_none_or(|room| room > LITTLE_ROOM);
        if enough() {
            return true;
        }
        for run in self.store.database.old_runs(self.now()).unwrap_or_default() {
            if self.store.films.delete(&run).is_ok() {
                let _ = self.store.database.forget_film(&run);
            }
            if enough() {
                return true;
            }
        }
        false
    }

    /// Runs that were going on when the service was interrupted: by a loss of power, say. They are not repeated,
    /// since nobody knows how far they have come.
    pub fn close_unfinished_runs(&self) -> Result<(), Failure> {
        for kept in self.store.database.unfinished_runs().map_err(told)? {
            let mut run = kept.run;
            run.ended = Some(run.started.max(self.now().min(run.started + SignedDuration::from_hours(1))));
            run.outcome = Some(Outcome::Failed("Tactotum was interrupted in the middle of it.".to_owned()));
            self.store.database.put_run(&run).map_err(told)?;
        }
        Ok(())
    }
}
