//! The moving image of the screen, for the film and for anybody who watches.

mod live;

use std::sync::{
    Arc, Weak,
    atomic::{AtomicUsize, Ordering},
};

use tactotum_adb::Device;
use tactotum_core::screen::Size;
use tokio::sync::Mutex;

use crate::{
    Session, Trouble,
    scrcpy::{Orders, Scrcpy, Want},
};
use live::Live;
pub use live::Viewer;

/// How a frame is packed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameKind {
    /// H.264 in Annex B form. The parameter sets come before every frame that can be shown alone.
    H264,
    /// A whole picture. Used when the phone cannot encode video, a few each second.
    Jpeg,
}

/// One frame of the moving image.
#[derive(Clone)]
pub struct Frame {
    /// How it is packed.
    pub kind: FrameKind,
    /// It can be shown without anything before it.
    pub key: bool,
    /// Its size, which changes when the phone is turned.
    pub size: Size,
    /// The phone's clock in microseconds. Only differences mean anything.
    pub micros: u64,
    /// The packed frame.
    pub bytes: Arc<[u8]>,
}

impl std::fmt::Debug for Frame {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Frame")
            .field("kind", &self.kind)
            .field("key", &self.key)
            .field("size", &self.size)
            .field("micros", &self.micros)
            .field("bytes", &self.bytes.len())
            .finish()
    }
}

/// Everything that makes pictures of one phone.
#[derive(Debug)]
pub(crate) struct Studio {
    device: Device,
    live: Mutex<Weak<Live>>,
    dark: Mutex<Option<(Scrcpy, Orders)>>,
    curtains: Arc<AtomicUsize>,
}

/// Nobody sees anything until this is dropped.
#[derive(Debug)]
pub(crate) struct Curtain {
    curtains: Arc<AtomicUsize>,
    live: Option<Arc<Live>>,
}

impl Drop for Curtain {
    fn drop(&mut self) {
        self.curtains.fetch_sub(1, Ordering::SeqCst);
        if let Some(live) = &self.live {
            live.begin_anew();
        }
    }
}

impl Studio {
    pub(crate) fn new(device: Device) -> Arc<Self> {
        Arc::new(Self { device, live: Mutex::default(), dark: Mutex::default(), curtains: Arc::default() })
    }

    /// Watches the screen, beginning with what is on it now.
    pub(crate) async fn view(&self, session: &Arc<Session>, longest: u32) -> Result<Viewer, Trouble> {
        self.live(session, longest).await.map(|(live, _)| live.join())
    }

    /// Watches the screen from now on. What was on it a moment ago is not shown any more.
    pub(crate) async fn view_from_now(
        &self,
        session: &Arc<Session>,
        longest: u32,
    ) -> Result<Viewer, Trouble> {
        let (live, is_new) = self.live(session, longest).await?;
        Ok(if is_new { live.join() } else { live.join_from_now() })
    }

    /// The stream that everybody shares, and whether it has only just begun.
    async fn live(&self, session: &Arc<Session>, longest: u32) -> Result<(Arc<Live>, bool), Trouble> {
        let mut place = self.live.lock().await;
        if let Some(live) = place.upgrade().filter(|live| live.is_running()) {
            return Ok((live, false));
        }
        let live = Live::start(&self.device, session, longest, Arc::clone(&self.curtains)).await?;
        *place = Arc::downgrade(&live);
        Ok((live, true))
    }

    /// Hides the screen from everybody who watches or films.
    pub(crate) async fn curtain(&self) -> Curtain {
        self.curtains.fetch_add(1, Ordering::SeqCst);
        Curtain { curtains: Arc::clone(&self.curtains), live: self.live.lock().await.upgrade() }
    }

    /// Turns the phone's own panel off or on. It also comes on again when the connection is lost.
    pub(crate) async fn dark(&self, dark: bool) -> Result<(), Trouble> {
        let mut place = self.dark.lock().await;
        if !dark {
            if let Some((_, mut orders)) = place.take() {
                orders.light(true).await.map_err(|error| Trouble::Other(error.to_string()))?;
            }
            return Ok(());
        }
        if place.is_none() {
            let trouble =
                |why: String| Trouble::Other(format!("the phone's panel cannot be kept dark: {why}"));
            let mut scrcpy = Scrcpy::start(&self.device, Want::Orders)
                .await
                .map_err(|error| trouble(error.to_string()))?;
            let mut orders = scrcpy.orders().ok_or_else(|| trouble("no connection".into()))?;
            orders.light(false).await.map_err(|error| trouble(error.to_string()))?;
            *place = Some((scrcpy, orders));
        }
        Ok(())
    }
}
