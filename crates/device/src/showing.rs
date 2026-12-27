//! Watching what a person does, to make a task of it.

use std::sync::Arc;

use serde_json::json;
use tactotum_core::demonstration::{Demonstration, Moment};
use tokio::sync::broadcast::{Receiver, error::RecvError};

use crate::{
    Trouble,
    helper::{Helper, wire},
};

/// Somebody is showing something. Dropping it forgets what was shown.
#[derive(Debug)]
pub struct Showing {
    helper: Option<Arc<Helper>>,
    news: Receiver<Option<wire::News>>,
    moments: Vec<Moment>,
}

impl Showing {
    pub(crate) const fn new(helper: Arc<Helper>, news: Receiver<Option<wire::News>>) -> Self {
        Self { helper: Some(helper), news, moments: Vec::new() }
    }

    /// Waits for the next thing that the person does. `None` if the phone is lost.
    pub async fn next(&mut self) -> Option<Moment> {
        loop {
            match self.news.recv().await {
                Ok(Some(wire::News::Moment(moment))) => {
                    self.moments.push((*moment).clone());
                    return Some(*moment);
                }
                Ok(None) | Err(RecvError::Closed) => return None,
                Ok(Some(_)) | Err(RecvError::Lagged(_)) => {}
            }
        }
    }

    /// The person has finished: everything that was shown.
    pub async fn finish(mut self) -> Result<Demonstration, Trouble> {
        let Some(helper) = self.helper.take() else { return Err(Trouble::NotConnected) };
        // What was still on its way arrives before the answer.
        let last = helper.ask("stop_watching", json!({})).await?;
        while let Ok(news) = self.news.try_recv() {
            if let Some(wire::News::Moment(moment)) = news {
                self.moments.push(*moment);
            }
        }
        Ok(Demonstration { moments: std::mem::take(&mut self.moments), last })
    }
}

impl Drop for Showing {
    fn drop(&mut self) {
        let Some(helper) = self.helper.take() else { return };
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            runtime.spawn(async move { helper.ask::<serde_json::Value>("stop_watching", json!({})).await });
        }
    }
}
