//! What went wrong, until its owner has seen it. A run that failed at five to midnight is not over at midnight.

use tactotum_core::run::{Run, RunId};
use tactotum_protocol::{Failure, News};

use super::Desk;
use super::cards::no_such_run;
use crate::store::told;

impl Desk {
    /// Runs that went wrong or need their owner, the newest first.
    pub fn attention(&self) -> Result<Vec<Run>, Failure> {
        self.store.database.unseen_runs().map_err(told)
    }

    /// Tells everybody that they are more or fewer now.
    pub fn attention_has_changed(&self) {
        match self.attention() {
            Ok(runs) => self.tell(News::Attention(runs)),
            Err(failure) => tracing::warn!(%failure, "nobody knows what went wrong"),
        }
    }

    /// The owner has seen it, or all of it.
    pub fn seen(&self, run: Option<&RunId>) -> Result<(), Failure> {
        let database = &self.store.database;
        if let Some(run) = run {
            database.run(run).map_err(told)?.ok_or_else(|| no_such_run(run))?;
        }
        if database.see_run(run).map_err(told)? {
            self.attention_has_changed();
        }
        Ok(())
    }
}
