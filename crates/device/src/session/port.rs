//! The session as the pilot sees it.

use std::time::Duration;

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::json;
use tactotum_core::{
    guard::Cleared,
    phone::{App, Presence},
    ports::{Phone, PhoneError, Settled},
    screen::{Generation, Picture, PictureFormat, Screen, Size},
};

use super::Session;

#[derive(Deserialize)]
struct AboutPicture {
    generation: u64,
    micros: u64,
    width: i32,
    height: i32,
    screen_width: i32,
    screen_height: i32,
}

impl Session {
    /// A picture, and when it was taken by the clock of the moving image.
    pub(crate) async fn picture_with_time(&self, longest: u32) -> Result<(Picture, u64), PhoneError> {
        let (about, bytes): (AboutPicture, _) =
            self.question("picture", json!({ "longest": longest })).await?;
        let picture = Picture {
            generation: Generation(about.generation),
            format: PictureFormat::Jpeg,
            size: Size { width: about.width, height: about.height },
            screen: Size { width: about.screen_width, height: about.screen_height },
            bytes,
        };
        Ok((picture, about.micros))
    }
}

#[async_trait]
impl Phone for Session {
    async fn look(&self) -> Result<Screen, PhoneError> {
        self.question("look", json!({})).await.map(|(screen, _)| screen)
    }

    async fn picture(&self, longest: u32) -> Result<Picture, PhoneError> {
        self.picture_with_time(longest).await.map(|(picture, _)| picture)
    }

    async fn act(&self, intent: &Cleared) -> Result<(), PhoneError> {
        // Not asked twice: if the connection breaks now, nobody knows whether it has been done.
        let intent = intent.intent();
        self.helper().await?.ask::<()>("act", json!({ "gesture": intent.gesture, "look": intent.look })).await
    }

    async fn settle(&self, quiet: Duration, limit: Duration) -> Result<Settled, PhoneError> {
        let details = json!({ "quiet": quiet.as_millis() as u64, "limit": limit.as_millis() as u64 });
        let (is_quiet, _) = self.question("settle", details).await?;
        Ok(if is_quiet { Settled::Quiet } else { Settled::StillMoving })
    }

    async fn apps(&self) -> Result<Vec<App>, PhoneError> {
        self.question("apps", json!({})).await.map(|(apps, _)| apps)
    }

    async fn presence(&self) -> Result<Presence, PhoneError> {
        self.question("presence", json!({})).await.map(|(presence, _)| presence)
    }
}
