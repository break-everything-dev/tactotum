//! Gets a task done on a phone: look, decide, act, check.
//!
//! [`run`] is all that the service needs. It is given a phone, models and a [`Guard`], and tells a [`Company`]
//! what is going on. A known [`Route`](tactotum_core::route::Route) is walked without asking a model; where it
//! does not fit any more, the model takes over and the route is mended. See `docs/pilot.md`.

mod asking;
mod carry;
mod circles;
mod company;
mod doubts;
mod drafts;
mod effect;
mod flight;
mod hands;
mod job;
mod learn_route;
mod lesson;
mod memory;
mod obstacles;
mod opening;
mod prompt;
mod reach;
mod sent;
mod stop;
mod trace;
mod view;
mod walk;
mod wishes;
mod work;

use std::{pin::pin, time::Duration};

use tactotum_core::{guard::Guard, ports::Phone, run::Outcome};

pub use company::{Alone, Answer, Company};
pub use job::{Job, Limits, Models, Remembered, Report, RouteNews};
pub use lesson::{Lesson, learn};
pub use stop::Stop;

/// After somebody has said stop, the longest that is spent on finding words for what is left on the phone.
const SAYING: Duration = Duration::from_millis(500);

/// Gets a job done, or finds out why it cannot be done.
///
/// The phone has to be awake and unlocked. Nothing is changed on it after this has returned; going home, locking
/// and switching off the screen are up to the caller.
pub async fn run(
    job: Job,
    phone: &dyn Phone,
    models: &Models,
    guard: &Guard,
    company: &dyn Company,
    stop: &Stop,
) -> Report {
    let mut flight = flight::Flight::new(job, phone, models, guard, company);
    let outcome = {
        // Whatever the flight is waiting for is dropped at once, even a model that is in the middle of a sentence.
        let flying = pin!(flight.fly());
        tokio::select! {
            biased;
            why = stop.wanted() => Outcome::Stopped(why),
            outcome = flying => outcome,
        }
    };
    let outcome = match outcome {
        // Nobody touches the phone any more, not even to tidy up.
        Outcome::Stopped(_) => {
            let left = tokio::time::timeout(SAYING, flight.where_ours_is_left()).await;
            let outcome = left.ok().flatten().map_or(outcome.clone(), |left| drafts::with(outcome, &left));
            flight.with_what_has_gone(outcome)
        }
        outcome => outcome,
    };
    flight.report(outcome)
}
