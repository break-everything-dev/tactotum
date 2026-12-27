//! How things stand, for clients.

use tactotum_core::run::RunId;
use tactotum_protocol::{Failure, RunCard, Status};
use tactotum_store::Kept;

use super::{Desk, Running};
use crate::store::{failure, told};

/// Steps are counted from one, so this is free for the picture of how a run ended.
pub const END: u32 = 0;

impl Desk {
    /// What is going on.
    pub async fn status(&self) -> Status {
        let phones = self.phone_cards().await;
        let next = self.next();
        let problems = self.problems();
        let attention = self.attention().unwrap_or_default();
        let state = self.state();
        let mut questions = Vec::new();
        let mut running = Vec::new();
        for one in state.running.values() {
            questions.extend(one.question.as_ref().map(|(question, _)| question.clone()));
            running.push(card_of(one));
        }
        let pause = state.agenda.paused();
        Status {
            phones,
            running,
            next,
            questions,
            paused: pause.is_some(),
            paused_until: pause.and_then(|pause| pause.until),
            attention,
            problems,
        }
    }

    /// What keeps things from working.
    fn problems(&self) -> Vec<Failure> {
        let mut problems = Vec::new();
        problems.extend(self.world.phones.trouble().map(crate::store::phone_trouble));
        let state = self.state();
        problems.extend(state.settings_problem.clone());
        if state.settings_problem.is_none()
            && state.settings.models.is_empty()
            && self.world.minds.are_needed()
        {
            problems.push(failure(
                "no model has been chosen yet, so nothing new can be worked out",
                "Choose one in the settings. A small one in Ollama is enough for a start.",
            ));
        }
        if state.settings.wake_computer && !self.world.clock.can_wake() {
            problems.push(failure(
                "this computer cannot be woken for a task",
                "Let systemd start the service (“tactotum service install”). It needs systemd 254 or newer.",
            ));
        }
        problems
    }

    /// Everything about a run, whether it is going on or over.
    pub fn run_card(&self, id: &RunId) -> Result<RunCard, Failure> {
        if let Some(running) = self.state().running.get(id) {
            return Ok(card_of(running));
        }
        let Kept { run, kept } = self.store.database.run(id).map_err(told)?.ok_or_else(|| no_such_run(id))?;
        let folder = self.store.films.of(id).map_err(told)?;
        let end_picture = folder.picture(END).exists();
        let film = folder.film();
        let film = (run.film && film.exists()).then(|| film.to_string_lossy().into_owned());
        let days = self.state().settings.keep_days;
        let until = run.ended.and_then(|ended| super::tidy::thrown_away_at(ended, days));
        let steps = self.store.database.steps(id).map_err(told)?;
        Ok(RunCard { run, steps, end_picture, film, kept, until: until.filter(|_| !kept) })
    }
}

fn card_of(running: &Running) -> RunCard {
    RunCard {
        run: running.run.clone(),
        steps: running.steps.clone(),
        end_picture: false,
        film: None,
        kept: false,
        until: None,
    }
}

pub fn no_such_run(id: &RunId) -> Failure {
    let name = tactotum_core::text::plain(&id.0, 60);
    failure(format!("there is no run called “{name}”"), "It may have been thrown away already.")
}
