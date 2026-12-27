//! The connection to one phone.

use std::{path::Path, time::Duration};

use async_trait::async_trait;
use tactotum_core::{
    guard::Cleared,
    phone::{App, Phone, Presence},
    ports::{self, PhoneError, Settled},
    screen::{Picture, Screen},
};
use tokio::sync::broadcast;

use crate::{Code, Filming, Locked, Notice, Posted, Showing, Trouble, Viewer, Work, Working};

/// Something that has happened on the phone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum News {
    /// The screen went on or off, or the phone was locked or unlocked. Ask for the presence.
    Presence,
    /// Somebody touched the glass.
    Finger,
    /// The connection is lost. The next call tries to mend it.
    Lost,
}

/// The connection to one phone, for everything that is done with it.
#[derive(Debug)]
pub struct Session {
    phone: Phone,
    news: broadcast::Sender<News>,
}

impl Session {
    /// The phone.
    pub const fn phone(&self) -> &Phone {
        &self.phone
    }

    /// What cannot be done with this phone, in words for people. Such as: `This phone refuses taps by cable. …`.
    pub fn limits(&self) -> Vec<String> {
        Vec::new()
    }

    /// What happens on the phone from now on.
    pub fn news(&self) -> broadcast::Receiver<News> {
        self.news.subscribe()
    }

    /// Begins to use the phone: the screen stays on, and a finger on the glass ends it.
    pub async fn begin(&self, _work: Work) -> Result<Working, Trouble> {
        Err(Trouble::NotConnected)
    }

    /// Wakes the phone and gets past the lock screen. Does nothing if it is already open. A code is tried once.
    pub async fn unlock(&self, _code: Option<&Code>) -> Result<(), Locked> {
        Err(Trouble::NotConnected.into())
    }

    /// Turns the screen off, which locks the phone.
    pub async fn lock(&self) -> Result<(), Trouble> {
        Err(Trouble::NotConnected)
    }

    /// Watches the screen. `longest` is the longer side of the image, at most; whoever comes first decides.
    pub async fn view(&self, _longest: u32) -> Result<Viewer, Trouble> {
        Err(Trouble::NotConnected)
    }

    /// Films the screen, with the phone's sound if wanted and possible.
    pub async fn film(&self, _to: &Path, _sound: bool) -> Result<Filming, Trouble> {
        Err(Trouble::NotConnected)
    }

    /// Shows a notice on the phone.
    pub async fn notice(&self, _notice: &Notice) -> Result<Posted, Trouble> {
        Err(Trouble::NotConnected)
    }

    /// Watches what a person does from now on.
    pub async fn show(&self) -> Result<Showing, Trouble> {
        Err(Trouble::NotConnected)
    }
}

#[async_trait]
impl ports::Phone for Session {
    async fn look(&self) -> Result<Screen, PhoneError> {
        Err(PhoneError::Lost("not connected".into()))
    }

    async fn picture(&self, _longest: u32) -> Result<Picture, PhoneError> {
        Err(PhoneError::Lost("not connected".into()))
    }

    async fn act(&self, _intent: &Cleared) -> Result<(), PhoneError> {
        Err(PhoneError::Lost("not connected".into()))
    }

    async fn settle(&self, _quiet: Duration, _limit: Duration) -> Result<Settled, PhoneError> {
        Err(PhoneError::Lost("not connected".into()))
    }

    async fn apps(&self) -> Result<Vec<App>, PhoneError> {
        Err(PhoneError::Lost("not connected".into()))
    }

    async fn presence(&self) -> Result<Presence, PhoneError> {
        Err(PhoneError::Lost("not connected".into()))
    }
}
