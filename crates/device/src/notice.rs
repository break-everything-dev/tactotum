//! A notice on the phone before a task begins.

use std::sync::Arc;

use serde_json::{Value, json};
use tokio::sync::broadcast;

use crate::{Session, helper::wire};

/// What to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// The first line: `Tactotum starts “Evening lights” in 5 minutes`.
    pub title: String,
    /// The second line.
    pub text: String,
    /// Offer the buttons *Skip*, *Later* and *Start now*.
    pub buttons: bool,
}

/// What the person has tapped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// Leave it out this time.
    Skip,
    /// Put it off.
    Later,
    /// Do not wait any longer.
    StartNow,
}

impl Answer {
    /// What we call it, and what people see.
    const ALL: [(Self, &str, &str); 3] = [
        (Self::Skip, "skip", "Skip"),
        (Self::Later, "later", "Later"),
        (Self::StartNow, "start_now", "Start now"),
    ];

    fn from_word(word: &str) -> Option<Self> {
        Self::ALL.iter().find(|(_, name, _)| *name == word).map(|(answer, _, _)| *answer)
    }
}

impl Notice {
    pub(crate) fn for_helper(&self) -> Value {
        let buttons: Vec<Value> = Answer::ALL
            .iter()
            .filter(|_| self.buttons)
            .map(|(_, answer, name)| json!({ "answer": answer, "name": name }))
            .collect();
        json!({ "title": self.title, "text": self.text, "buttons": buttons })
    }
}

/// A notice on the phone. Dropping it takes it away.
#[derive(Debug)]
pub struct Posted {
    session: Arc<Session>,
    answers: broadcast::Receiver<Option<wire::News>>,
}

impl Posted {
    pub(crate) const fn new(session: Arc<Session>, answers: broadcast::Receiver<Option<wire::News>>) -> Self {
        Self { session, answers }
    }

    /// Waits until somebody has tapped a button. Never returns if there are none, or if the connection is lost and the
    /// notice with it.
    pub async fn answer(&mut self) -> Answer {
        loop {
            match self.answers.recv().await {
                Ok(Some(wire::News::Answer(word))) => {
                    if let Some(answer) = Answer::from_word(&word) {
                        return answer;
                    }
                }
                Err(broadcast::error::RecvError::Closed) => std::future::pending().await,
                Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
            }
        }
    }
}

impl Drop for Posted {
    fn drop(&mut self) {
        let session = Arc::clone(&self.session);
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            runtime.spawn(async move {
                if let Ok(helper) = session.helper().await {
                    let _ = helper.ask::<()>("remove_notice", json!({})).await; // It is gone with the helper.
                }
            });
        }
    }
}
