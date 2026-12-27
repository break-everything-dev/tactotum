//! The time during which we use the phone: the screen stays on, and a finger on the glass ends it.

use std::sync::Arc;

use serde_json::{Value, json};
use tactotum_core::ports::PhoneError;
use tokio::sync::watch;

use crate::Session;

/// How the phone is to be treated during a run.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Work {
    /// Packages that the helper keeps its hands off, whatever it is told: see `Guard::packages`.
    pub out_of_bounds: Vec<String>,
    /// Keep the phone's own panel dark. The film and the pictures still show everything.
    pub dark: bool,
    /// Carry on if somebody touches the glass.
    pub despite_fingers: bool,
}

impl Work {
    pub(crate) fn for_helper(&self) -> Value {
        json!({ "out_of_bounds": self.out_of_bounds, "despite_fingers": self.despite_fingers })
    }
}

/// We are using the phone. Dropping it gives the phone back.
#[derive(Debug)]
pub struct Working {
    session: Option<Arc<Session>>,
    fingers: watch::Receiver<u64>,
    before: u64,
    work: Work,
}

impl Working {
    pub(crate) const fn new(
        session: Arc<Session>,
        fingers: watch::Receiver<u64>,
        before: u64,
        work: Work,
    ) -> Self {
        Self { session: Some(session), fingers, before, work }
    }

    /// Waits until somebody touches the glass. From then on, every gesture is refused with
    /// [`PhoneError::TakenOver`]. Never returns if the work goes on despite fingers.
    pub async fn taken_over(&self) -> PhoneError {
        let mut fingers = self.fingers.clone();
        if self.work.despite_fingers || fingers.wait_for(|count| *count > self.before).await.is_err() {
            std::future::pending::<()>().await;
        }
        PhoneError::TakenOver
    }

    /// Gives the phone back and waits until it has it.
    pub async fn end(mut self) {
        if let Some(session) = self.session.take() {
            session.end(&self.work).await;
        }
    }
}

impl Drop for Working {
    fn drop(&mut self) {
        let Some(session) = self.session.take() else { return };
        let work = std::mem::take(&mut self.work);
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            runtime.spawn(async move { session.end(&work).await });
        }
    }
}
