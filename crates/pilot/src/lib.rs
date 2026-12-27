//! Gets a task done on a phone: look, decide, act, check.
//!
//! [`run`] is all that the service needs. It is given a phone, models and a [`Guard`], and tells a [`Company`]
//! what is going on. A known [`Route`](tactotum_core::route::Route) is walked without asking a model; where it
//! does not fit any more, the model takes over and the route is mended. See `docs/pilot.md`.

mod company;
mod job;
mod lesson;
mod stop;

use tactotum_core::{guard::Guard, ports::Phone, run::Outcome};

pub use company::{Alone, Company};
pub use job::{Job, Limits, Models, Remembered, Report, RouteNews};
pub use lesson::{Lesson, learn};
pub use stop::Stop;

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
    let _ = (job, models, guard, company, stop);
    let presence = phone.presence().await;
    tracing::debug!(?presence, "nothing is done yet");
    Report {
        outcome: Outcome::Failed("Tactotum cannot do this yet.".into()),
        steps: Vec::new(),
        effort: tactotum_core::run::Effort::default(),
        route: RouteNews::Same,
        notebook: None,
        journal: None,
        models: Vec::new(),
    }
}
