//! Stopping a run from outside.

use std::{fmt, sync::Arc};

use tokio::sync::watch;

/// Stops a run at any moment, even while a model is thinking. Copies stop the same run.
#[derive(Clone)]
pub struct Stop(Arc<watch::Sender<Option<String>>>);

impl Default for Stop {
    fn default() -> Self {
        Self(Arc::new(watch::Sender::new(None)))
    }
}

impl Stop {
    /// Stop now, and say why, in words for people: `You have pressed stop.` The first reason counts.
    pub fn now(&self, why: &str) {
        self.0.send_if_modified(|reason| {
            let first = reason.is_none();
            if first {
                *reason = Some(why.to_owned());
            }
            first
        });
    }

    /// Why the run is to be stopped, if it is.
    pub fn reason(&self) -> Option<String> {
        self.0.borrow().clone()
    }

    /// Comes back when the run is to be stopped, with the reason.
    pub async fn wanted(&self) -> String {
        let mut changes = self.0.subscribe();
        // Let go of the channel at once: whoever waits here may be moved to another thread.
        let reason = changes.wait_for(Option::is_some).await.map(|reason| reason.clone());
        // The sender lives as long as `self`, so the wait cannot fail.
        match reason {
            Ok(reason) => reason.unwrap_or_default(),
            Err(_) => std::future::pending().await,
        }
    }
}

impl fmt::Debug for Stop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Stop").field(&self.reason()).finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_first_reason_counts_and_everybody_hears_it() {
        let stop = Stop::default();
        let other = stop.clone();
        assert_eq!(stop.reason(), None);
        other.now("Somebody has touched the phone.");
        stop.now("You have pressed stop.");
        assert_eq!(stop.wanted().await, "Somebody has touched the phone.");
    }
}
