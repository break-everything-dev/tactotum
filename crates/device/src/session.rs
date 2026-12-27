//! The connection to one phone.

mod port;

use std::{
    path::Path,
    sync::{Arc, Mutex, PoisonError, Weak},
    time::Duration,
};

use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tactotum_adb::Device;
use tactotum_core::{phone::Phone, ports::PhoneError};
use tokio::{
    sync::{Mutex as AsyncMutex, broadcast, watch},
    time::Instant,
};

use crate::{
    Camera, Code, Filming, Locked, Notice, Posted, Showing, Trouble, Viewer, Work, Working,
    helper::{Helper, stay_in_touch, wire},
    image::Studio,
    unlock,
};

/// So long we wait for a phone to come back after its cable has wobbled.
const HICCUP: Duration = Duration::from_secs(8);

/// The helper goes home when it has not been needed for so long. It costs the phone a little as long as it runs.
const IDLE: Duration = Duration::from_secs(90);

/// Something that has happened on the phone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum News {
    /// The screen went on or off. Ask for the presence.
    Presence,
    /// Somebody touched the glass.
    Finger,
    /// The connection is lost. The next call tries to mend it.
    Lost,
}

/// The connection to one phone, for everything that is done with it.
#[derive(Debug)]
pub struct Session {
    itself: Weak<Self>,
    phone: Phone,
    device: Device,
    helper: AsyncMutex<Option<Arc<Helper>>>,
    /// What the helper tells, as it tells it. `None`: it is gone.
    raw: broadcast::Sender<Option<wire::News>>,
    news: broadcast::Sender<News>,
    /// How often somebody has touched the glass.
    fingers: watch::Sender<u64>,
    /// How the phone is treated at the moment, to tell a new helper after a hiccup.
    work: Mutex<Option<Work>>,
    used: Mutex<Instant>,
    studio: Arc<Studio>,
    skills: Mutex<Skills>,
}

/// What we can do with this phone, as far as we know.
#[derive(Debug, Clone, Copy)]
struct Skills {
    can_touch: bool,
    feels_fingers: bool,
}

impl Session {
    /// A session with a phone. Nothing is asked of the phone before it is needed.
    pub(crate) fn new(phone: Phone, device: Device) -> Arc<Self> {
        let raw = broadcast::channel(256).0;
        let session = Arc::new_cyclic(|itself| Self {
            itself: Weak::clone(itself),
            phone,
            studio: Studio::new(device.clone()),
            device,
            helper: AsyncMutex::default(),
            raw,
            news: broadcast::channel(64).0,
            fingers: watch::channel(0).0,
            work: Mutex::default(),
            used: Mutex::new(Instant::now()),
            skills: Mutex::new(Skills { can_touch: true, feels_fingers: true }),
        });
        tokio::spawn(pass_on(session.raw.subscribe(), session.news.clone(), session.fingers.clone()));
        tokio::spawn(send_home(Arc::downgrade(&session)));
        session
    }

    /// The phone.
    pub const fn phone(&self) -> &Phone {
        &self.phone
    }

    pub(crate) const fn device(&self) -> &Device {
        &self.device
    }

    /// What cannot be done with this phone, in words for people.
    pub fn limits(&self) -> Vec<String> {
        let skills = *lock(&self.skills);
        let mut limits = Vec::new();
        if !skills.can_touch {
            limits.push(
                "This phone does not let us touch its screen, so some things cannot be done. In its developer \
                 options, turn on “USB debugging (Security settings)”, then restart it."
                    .to_owned(),
            );
        }
        if self.phone.api < crate::filming::SOUND_SINCE {
            limits.push("Films of this phone have no sound. That needs Android 13 or newer.".to_owned());
        }
        if !skills.feels_fingers {
            limits.push(
                "This phone does not tell us when you touch it, so a task does not stop by itself."
                    .to_owned(),
            );
        }
        limits
    }

    /// What happens on the phone from now on.
    pub fn news(&self) -> broadcast::Receiver<News> {
        self.news.subscribe()
    }

    /// Begins to use the phone: the screen stays on, and a finger on the glass ends it.
    pub async fn begin(self: &Arc<Self>, work: Work) -> Result<Working, Trouble> {
        // From here on, not from when the phone has answered: the finger may be quicker.
        let fingers = self.fingers.subscribe();
        let before = *fingers.borrow();
        let helper = self.helper().await?;
        helper.ask::<()>("begin", work.for_helper()).await?;
        if work.dark {
            self.studio.dark(true).await?;
        }
        *lock(&self.work) = Some(work.clone());
        Ok(Working::new(Arc::clone(self), fingers, before, work))
    }

    pub(crate) async fn end(&self, work: &Work) {
        lock(&self.work).take();
        if work.dark
            && let Err(error) = self.studio.dark(false).await
        {
            tracing::warn!(%error, "could not light the panel again");
        }
        let there = self.helper.lock().await.clone();
        if let Some(helper) = there.filter(|helper| helper.is_there()) {
            // If it is gone, the phone has been given back already.
            let _ = helper.ask::<()>("end", json!({})).await;
        }
    }

    /// Wakes the phone and gets past the lock screen. Does nothing if it is already open. A code is tried once.
    pub async fn unlock(&self, code: Option<&Code>) -> Result<(), Locked> {
        let helper = self.helper().await.map_err(Trouble::from)?;
        // Nobody sees, live or later, how the code is entered.
        let _curtain = self.studio.curtain();
        unlock::unlock(&helper, self.phone.link, code).await
    }

    /// Turns the screen off and locks the phone.
    pub async fn lock(&self) -> Result<(), Trouble> {
        let asleep: bool = self.helper().await?.ask("lock", json!({})).await?;
        if asleep { Ok(()) } else { Err(Trouble::Other("the phone does not want to go to sleep".into())) }
    }

    /// Watches the screen. `longest` is the longer side of the image, at most; whoever comes first decides.
    pub async fn view(self: &Arc<Self>, longest: u32) -> Result<Viewer, Trouble> {
        self.studio.view(self, longest).await
    }

    /// Gets a camera ready, in the background. Best called right before [`Session::unlock`]: then it is ready when the
    /// phone is. It keeps nothing until [`Camera::film`] is called, when it is known what is in front: whatever the
    /// owner had left open must not be on a film.
    pub fn camera(self: &Arc<Self>) -> Camera {
        Camera::new(self)
    }

    /// Films the screen from now on, for whoever has nothing to prepare. See [`Camera::film`].
    pub fn film(self: &Arc<Self>, to: &Path, sound: bool) -> Filming {
        self.camera().film(to, sound)
    }

    pub(crate) fn studio(&self) -> &Arc<Studio> {
        &self.studio
    }

    /// Shows a notice on the phone, in place of the one before.
    pub async fn notice(self: &Arc<Self>, notice: &Notice) -> Result<Posted, Trouble> {
        let answers = self.raw.subscribe();
        let shown: bool = self.helper().await?.ask("notice", notice.for_helper()).await?;
        if !shown {
            return Err(Trouble::Other("the phone does not show our notices".into()));
        }
        Ok(Posted::new(Arc::clone(self), answers))
    }

    /// Watches what a person does from now on.
    pub async fn show(self: &Arc<Self>) -> Result<Showing, Trouble> {
        let moments = self.raw.subscribe();
        let helper = self.helper().await?;
        helper.ask::<()>("watch", json!({})).await?;
        Ok(Showing::new(helper, moments))
    }

    /// The helper, started or found again if need be.
    pub(crate) async fn helper(&self) -> Result<Arc<Helper>, PhoneError> {
        *lock(&self.used) = Instant::now();
        let mut place = self.helper.lock().await;
        if let Some(helper) = place.as_ref().filter(|helper| helper.is_there()) {
            return Ok(Arc::clone(helper));
        }
        let had_one = place.take().is_some();
        if had_one && !self.device.wait(HICCUP).await {
            return Err(PhoneError::Lost("it does not come back".into()));
        }
        let helper = Arc::new(Helper::connect(&self.device, self.raw.clone()).await?);
        let work = lock(&self.work).clone();
        if let Some(work) = work {
            helper.ask::<()>("begin", work.for_helper()).await?;
        }
        *place = Some(Arc::clone(&helper));
        drop(place);
        tokio::spawn(stay_in_touch(Arc::downgrade(&helper)));
        lock(&self.skills).can_touch = helper.skills.can_touch;
        // The helper has to look for the glass first, and nobody has to wait for that.
        let (session, asked) = (Weak::clone(&self.itself), Arc::clone(&helper));
        tokio::spawn(async move {
            let answer = asked.ask("feels_fingers", json!({})).await;
            if let (Some(session), Ok(feels_fingers)) = (session.upgrade(), answer) {
                lock(&session.skills).feels_fingers = feels_fingers;
            }
        });
        Ok(helper)
    }

    /// Asks for something that does no harm if it is asked twice, and does so after a hiccup.
    pub(crate) async fn question<T: DeserializeOwned>(
        &self,
        what: &str,
        details: Value,
    ) -> Result<(T, Vec<u8>), PhoneError> {
        match self.helper().await?.ask_with(what, details.clone(), &[]).await {
            Err(PhoneError::Lost(why)) => {
                tracing::info!(%why, "asking the phone again");
                self.helper().await?.ask_with(what, details, &[]).await
            }
            answer => answer,
        }
    }
}

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Tells everybody what the helper tells, as far as it concerns them.
async fn pass_on(
    mut raw: broadcast::Receiver<Option<wire::News>>,
    news: broadcast::Sender<News>,
    fingers: watch::Sender<u64>,
) {
    loop {
        let happened = match raw.recv().await {
            Ok(Some(wire::News::Finger)) => {
                fingers.send_modify(|count| *count += 1);
                News::Finger
            }
            Ok(Some(wire::News::Presence)) => News::Presence,
            Ok(None) => News::Lost,
            Ok(Some(_)) | Err(broadcast::error::RecvError::Lagged(_)) => continue,
            Err(broadcast::error::RecvError::Closed) => return,
        };
        let _ = news.send(happened); // Nobody has to listen.
    }
}

/// Lets the helper go when nobody has needed it for a while. Whoever holds on to it still does.
async fn send_home(session: Weak<Session>) {
    loop {
        tokio::time::sleep(IDLE / 3).await;
        let Some(session) = session.upgrade() else { return };
        let mut place = session.helper.lock().await;
        let idle = lock(&session.used).elapsed() > IDLE && lock(&session.work).is_none();
        if idle && let Some(helper) = place.take_if(|helper| Arc::strong_count(helper) == 1) {
            tracing::debug!("the helper is not needed for now");
            helper.hang_up().await;
        }
    }
}
