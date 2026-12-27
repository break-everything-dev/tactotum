//! The screen of a phone as whole pictures, for a client that cannot decode video.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use tactotum_core::ports::PhoneError;
use tactotum_device::{Frame, FrameKind};
use tokio::time::Instant;

use crate::world::{Handset, View};

/// Not more often than this. It is enough to see what is going on, and leaves the phone in peace.
const BETWEEN: Duration = Duration::from_millis(250);

/// Takes a picture a few times each second and passes on those that differ from the one before.
pub struct Pictures {
    handset: Arc<dyn Handset>,
    longest: u32,
    began: Instant,
    next: Instant,
    last: Arc<[u8]>,
}

impl Pictures {
    pub fn new(handset: Arc<dyn Handset>, longest: u32) -> Self {
        let now = Instant::now();
        Self { handset, longest, began: now, next: now, last: Arc::default() }
    }
}

#[async_trait]
impl View for Pictures {
    async fn next(&mut self) -> Option<Frame> {
        loop {
            tokio::time::sleep_until(self.next).await;
            self.next = Instant::now() + BETWEEN;
            let picture = match self.handset.picture(self.longest).await {
                Ok(picture) => picture,
                Err(PhoneError::Lost(_)) => return None,
                // An app that forbids pictures may be gone in a moment.
                Err(error) => {
                    tracing::debug!(%error, "there is no picture just now");
                    continue;
                }
            };
            if *picture.bytes == *self.last {
                continue;
            }
            self.last = picture.bytes.into();
            return Some(Frame {
                kind: FrameKind::Jpeg,
                key: true,
                size: picture.size,
                micros: self.began.elapsed().as_micros() as u64,
                bytes: self.last.clone(),
            });
        }
    }
}
