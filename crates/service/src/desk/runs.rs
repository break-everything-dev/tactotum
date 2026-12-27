//! Runs that are over, and stopping those that are not.

use base64::Engine as _;
use tactotum_core::run::{Run, RunId};
use tactotum_core::task::TaskId;
use tactotum_protocol::{Failure, News};

use super::Desk;
use super::cards::{END, no_such_run};
use crate::store::{failure, told};

/// So many runs are told at once, at most.
const PAGE: u32 = 500;

impl Desk {
    /// Runs, the newest first, also those that are still going on.
    pub fn runs(
        &self,
        task: Option<&TaskId>,
        limit: u32,
        before: Option<&RunId>,
    ) -> Result<Vec<Run>, Failure> {
        let runs = self.store.database.runs(task, limit.min(PAGE), before).map_err(told)?;
        let state = self.state();
        let now = |run: Run| state.running.get(&run.id).map_or(run, |running| running.run.clone());
        Ok(runs.into_iter().map(|kept| now(kept.run)).collect())
    }

    pub fn stop(&self, id: &RunId) -> Result<(), Failure> {
        match self.state().running.get(id) {
            Some(running) => {
                running.stop.now("You have pressed stop.");
                Ok(())
            }
            None => Err(failure("this run is over already", None)),
        }
    }

    /// Somebody has answered the question of a run.
    pub fn answer(&self, id: &RunId, yes: bool) -> Result<(), Failure> {
        let question = self.state().running.get_mut(id).and_then(|running| running.question.take());
        let (_, answer) =
            question.ok_or_else(|| failure("nobody has asked anything, or it was answered already", None))?;
        // If the run has ended in this moment, nobody needs the answer.
        let _ = answer.send(yes);
        self.tell(News::Answered { run: id.clone() });
        Ok(())
    }

    pub fn keep(&self, id: &RunId, keep: bool) -> Result<(), Failure> {
        if self.store.database.keep_run(id, keep).map_err(told)? { Ok(()) } else { Err(no_such_run(id)) }
    }

    pub fn delete_run(&self, id: &RunId) -> Result<(), Failure> {
        if self.state().running.contains_key(id) {
            return Err(failure("this run is still going on", "Stop it first."));
        }
        let run = self.store.database.run(id).map_err(told)?.ok_or_else(|| no_such_run(id))?.run;
        self.store.films.delete(id).map_err(told)?;
        self.store.database.delete_run(id).map_err(told)?;
        self.attention_has_changed();
        if run.task.is_some() {
            self.tell(News::Tasks);
        }
        Ok(())
    }

    /// The picture from before a step, in base64.
    pub fn step_picture(&self, id: &RunId, step: u32) -> Result<String, Failure> {
        let file = self.store.films.of(id).map_err(told)?.picture(step);
        let what = if step == END {
            "there is no picture of how it ended"
        } else {
            "there is no picture of this step"
        };
        let picture = std::fs::read(file).map_err(|_| failure(what, None))?;
        Ok(base64::engine::general_purpose::STANDARD.encode(picture))
    }
}
