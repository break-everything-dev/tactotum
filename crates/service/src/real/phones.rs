//! The phones that ADB knows, as the service wants to see them.

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use tactotum_core::demonstration::{Demonstration, Moment};
use tactotum_core::guard::Cleared;
use tactotum_core::phone::{App, Phone, PhoneId, Presence};
use tactotum_core::ports::{self, PhoneError, Settled};
use tactotum_core::screen::{Picture, Screen};
use tactotum_device::{
    Answer, Code, Filmed, Filming, Frame, Locked, Nearby, News, Notice, Posted, Session, Showing, Trouble,
    Viewer, Work, Working,
};
use tokio::sync::{broadcast, watch};

use crate::world::{Camera, Film, Handset, Hold, OnPhone, Phones, Show, View};

/// If there is no `adb`, whoever asks for phones has us look again, but not more often than this.
const LOOK_AGAIN: Duration = Duration::from_secs(5);

/// The phones that ADB knows. It works without `adb` too, and then says what is missing.
pub struct RealPhones {
    /// Copied from ADB's list, so that whoever listens hears of phones even if `adb` was installed later.
    list: watch::Sender<Vec<Phone>>,
    adb: tokio::sync::Mutex<Adb>,
    trouble: Mutex<Option<Trouble>>,
}

#[derive(Default)]
struct Adb {
    phones: Option<Arc<tactotum_device::Phones>>,
    looked: Option<Instant>,
}

impl RealPhones {
    /// Looks for ADB in the background.
    pub fn find() -> Arc<Self> {
        let phones = Arc::new(Self {
            list: watch::Sender::default(),
            adb: tokio::sync::Mutex::default(),
            trouble: Mutex::default(),
        });
        let found = phones.clone();
        tokio::spawn(async move { found.adb().await.map(drop) });
        phones
    }

    async fn adb(&self) -> Result<Arc<tactotum_device::Phones>, Trouble> {
        let mut adb = self.adb.lock().await;
        if let Some(phones) = &adb.phones {
            return Ok(phones.clone());
        }
        if adb.looked.is_some_and(|looked| looked.elapsed() < LOOK_AGAIN) {
            return Err(self.trouble().unwrap_or(Trouble::NoAdb));
        }
        let found = tactotum_device::Phones::open().await;
        adb.looked = Some(Instant::now());
        *self.trouble.lock().unwrap_or_else(PoisonError::into_inner) = found.as_ref().err().cloned();
        let phones = Arc::new(found?);
        adb.phones = Some(phones.clone());
        let (list, mut changes) = (self.list.clone(), phones.watch());
        tokio::spawn(async move {
            loop {
                list.send_replace(changes.borrow_and_update().clone());
                if changes.changed().await.is_err() {
                    return;
                }
            }
        });
        Ok(phones)
    }
}

#[async_trait]
impl Phones for RealPhones {
    fn watch(&self) -> watch::Receiver<Vec<Phone>> {
        self.list.subscribe()
    }

    fn trouble(&self) -> Option<Trouble> {
        self.trouble.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    async fn nearby(&self) -> Result<Vec<Nearby>, Trouble> {
        self.adb().await?.nearby().await
    }

    async fn pair(&self, address: &str, code: &str) -> Result<(), Trouble> {
        self.adb().await?.pair(address, code).await
    }

    async fn connect(&self, address: &str) -> Result<(), Trouble> {
        self.adb().await?.connect(address).await
    }

    async fn disconnect(&self, phone: &PhoneId) -> Result<(), Trouble> {
        self.adb().await?.disconnect(phone).await
    }

    async fn handset(&self, phone: &PhoneId) -> Result<Arc<dyn Handset>, Trouble> {
        let session = self.adb().await?.session(phone).await?;
        Ok(Arc::new(RealHandset(session)))
    }
}

struct RealHandset(Arc<Session>);

#[async_trait]
impl ports::Phone for RealHandset {
    async fn look(&self) -> Result<Screen, PhoneError> {
        self.0.look().await
    }

    async fn picture(&self, longest: u32) -> Result<Picture, PhoneError> {
        self.0.picture(longest).await
    }

    async fn act(&self, intent: &Cleared) -> Result<(), PhoneError> {
        self.0.act(intent).await
    }

    async fn settle(&self, quiet: Duration, limit: Duration) -> Result<Settled, PhoneError> {
        self.0.settle(quiet, limit).await
    }

    async fn apps(&self) -> Result<Vec<App>, PhoneError> {
        self.0.apps().await
    }

    async fn presence(&self) -> Result<Presence, PhoneError> {
        self.0.presence().await
    }
}

#[async_trait]
impl Handset for RealHandset {
    fn as_phone(&self) -> &dyn ports::Phone {
        &*self.0
    }

    fn limits(&self) -> Vec<String> {
        self.0.limits()
    }

    fn news(&self) -> broadcast::Receiver<News> {
        self.0.news()
    }

    async fn begin(&self, work: Work) -> Result<Box<dyn Hold>, Trouble> {
        Ok(Box::new(self.0.begin(work).await?))
    }

    async fn unlock(&self, code: Option<&Code>) -> Result<(), Locked> {
        self.0.unlock(code).await
    }

    async fn lock(&self) -> Result<(), Trouble> {
        self.0.lock().await
    }

    async fn view(&self, longest: u32) -> Result<Box<dyn View>, Trouble> {
        Ok(Box::new(self.0.view(longest).await?))
    }

    fn camera(&self) -> Option<Box<dyn Camera>> {
        Some(Box::new(self.0.camera()))
    }

    async fn notice(&self, notice: &Notice) -> Result<Box<dyn OnPhone>, Trouble> {
        Ok(Box::new(self.0.notice(notice).await?))
    }

    async fn show(&self) -> Result<Box<dyn Show>, Trouble> {
        Ok(Box::new(self.0.show().await?))
    }
}

#[async_trait]
impl Hold for Working {
    async fn taken_over(&self) -> PhoneError {
        Self::taken_over(self).await
    }

    async fn end(self: Box<Self>) {
        Self::end(*self).await;
    }
}

#[async_trait]
impl View for Viewer {
    async fn next(&mut self) -> Option<Frame> {
        Self::next(self).await
    }
}

impl Camera for tactotum_device::Camera {
    fn film(self: Box<Self>, to: &Path, sound: bool) -> Box<dyn Film> {
        Box::new(Self::film(*self, to, sound))
    }
}

#[async_trait]
impl Film for Filming {
    fn position(&self) -> Duration {
        Self::position(self)
    }

    async fn finish(self: Box<Self>) -> Result<Filmed, Trouble> {
        Self::finish(*self).await
    }
}

#[async_trait]
impl OnPhone for Posted {
    async fn answer(&mut self) -> Answer {
        Self::answer(self).await
    }
}

#[async_trait]
impl Show for Showing {
    async fn next(&mut self) -> Option<Moment> {
        Self::next(self).await
    }

    async fn finish(self: Box<Self>) -> Result<Demonstration, Trouble> {
        Self::finish(*self).await
    }
}
