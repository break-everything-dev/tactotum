//! One stream from the phone for any number of viewers.

use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use tactotum_adb::Device;
use tactotum_core::screen::Size;
use tokio::{
    sync::{Notify, broadcast, oneshot},
    task::AbortHandle,
    time::{Instant, timeout},
};

use super::{Frame, FrameKind};
use crate::{
    Session, Trouble,
    scrcpy::{Orders, Packet, Scrcpy, Want},
    session::lock,
};

/// Whoever is further behind goes on with the present.
const BACKLOG: usize = 120;

/// So long the phone may take to send its first frame. Otherwise we take pictures one by one.
const FIRST_FRAME: Duration = Duration::from_secs(20);

/// The time from one picture to the next if the phone cannot encode video.
const SLOW_FRAME: Duration = Duration::from_millis(250);

/// A cable that wobbles comes back within this time.
const HICCUP: Duration = Duration::from_secs(8);

/// The stream. It ends when nobody holds it any more.
#[derive(Debug)]
pub(crate) struct Live {
    shared: Arc<Shared>,
    pump: AbortHandle,
}

impl Drop for Live {
    fn drop(&mut self) {
        self.pump.abort();
    }
}

#[derive(Debug)]
struct Shared {
    stage: Mutex<Stage>,
    /// Somebody wants a new series of pictures.
    anew: Notify,
    curtains: Arc<AtomicUsize>,
}

#[derive(Debug)]
struct Stage {
    /// Nobody sends any more if this is gone.
    sender: Option<broadcast::Sender<Numbered>>,
    /// How many series of pictures the phone has begun. There is a new one when it is turned or asked to.
    series: u64,
    /// Everything since the last frame that can be shown alone. A still screen sends nothing, so whoever joins has
    /// to be given what is there.
    recent: Vec<Numbered>,
}

/// A frame and the series that it belongs to.
type Numbered = (u64, Frame);

impl Shared {
    fn show(&self, frame: Frame) {
        let mut stage = lock(&self.stage);
        if self.curtains.load(Ordering::SeqCst) > 0 {
            stage.recent.clear();
            return;
        }
        if frame.key {
            stage.recent.clear();
        } else if stage.recent.is_empty() {
            return; // Nothing to build on, after a curtain. A new series is on its way.
        }
        let numbered = (stage.series, frame);
        stage.recent.push(numbered.clone());
        if let Some(sender) = &stage.sender {
            let _ = sender.send(numbered); // Nobody may be watching right now.
        }
    }

    fn new_series(&self) {
        lock(&self.stage).series += 1;
    }
}

impl Live {
    /// Starts the stream and waits until the first frame is there.
    pub(super) async fn start(
        device: &Device,
        session: &Arc<Session>,
        longest: u32,
        curtains: Arc<AtomicUsize>,
    ) -> Result<Arc<Self>, Trouble> {
        let shared = Arc::new(Shared {
            stage: Mutex::new(Stage {
                sender: Some(broadcast::channel(BACKLOG).0),
                series: 0,
                recent: Vec::new(),
            }),
            anew: Notify::new(),
            curtains,
        });
        let (ready, first) = oneshot::channel();
        let pump = Pump {
            device: device.clone(),
            session: Arc::downgrade(session),
            longest,
            shared: Arc::clone(&shared),
            ready: Some(ready),
        };
        let pump = tokio::spawn(pump.run()).abort_handle();
        let live = Arc::new(Self { shared, pump });
        match first.await {
            Ok(()) => Ok(live),
            Err(_) => Err(Trouble::Other("the phone does not show its screen".into())),
        }
    }

    pub(super) fn is_running(&self) -> bool {
        lock(&self.shared.stage).sender.is_some()
    }

    /// Asks for a new series of pictures.
    pub(super) fn begin_anew(&self) {
        self.shared.anew.notify_one();
    }

    /// Joins with what is on the screen now.
    pub(super) fn join(self: Arc<Self>) -> Viewer {
        let (frames, waiting) = self.seat();
        if waiting.is_empty() {
            self.begin_anew(); // There was a curtain, and a still screen would send nothing more.
        }
        Viewer { live: self, frames, waiting, needs_key: true, series: 0 }
    }

    /// Nothing can come between what has been and what will be.
    fn seat(&self) -> (broadcast::Receiver<Numbered>, VecDeque<Numbered>) {
        let stage = lock(&self.shared.stage);
        let frames = match &stage.sender {
            Some(sender) => sender.subscribe(),
            None => broadcast::channel(1).1, // It is closed, which tells that there is nothing more.
        };
        (frames, stage.recent.iter().cloned().collect())
    }
}

/// Somebody who watches the screen. Any number of them share one stream from the phone, which ends with the last.
#[derive(Debug)]
pub struct Viewer {
    live: Arc<Live>,
    frames: broadcast::Receiver<Numbered>,
    waiting: VecDeque<Numbered>,
    needs_key: bool,
    /// The series of the frame that was given out last.
    series: u64,
}

impl Viewer {
    /// Waits for the next frame. The first one can always be shown alone. Whoever is too slow misses frames,
    /// and goes on with one that can be shown alone. `None` when the phone is gone. Nothing is lost if this is
    /// dropped before it returns.
    pub async fn next(&mut self) -> Option<Frame> {
        loop {
            let (series, frame) = match self.waiting.pop_front() {
                Some(frame) => frame,
                None => match self.frames.recv().await {
                    Ok(frame) => frame,
                    Err(broadcast::error::RecvError::Lagged(missed)) => {
                        tracing::debug!(missed, "a viewer was too slow");
                        (self.frames, self.waiting) = self.live.seat();
                        self.needs_key = true;
                        continue;
                    }
                    Err(broadcast::error::RecvError::Closed) => return None,
                },
            };
            if frame.key || !self.needs_key {
                self.needs_key = false;
                self.series = series;
                return Some(frame);
            }
        }
    }

    /// Waits for the first picture that stands alone and was made at this time of the phone or later. What came before
    /// is not given out, not even if it has been under way for long. `None` when the phone is gone.
    pub(crate) async fn first_since(&mut self, micros: u64) -> Option<Frame> {
        self.live.begin_anew();
        loop {
            let frame = self.next().await?;
            if frame.key {
                if frame.micros >= micros {
                    return Some(frame);
                }
                // The phone was quicker than that, and a still screen sends nothing more by itself.
                self.live.begin_anew();
            }
        }
    }

    /// Asks the phone for pictures of the present. They have come when [`Viewer::shows`] says so. Whoever stops
    /// watching without this misses what a slow encoder still holds back.
    pub(crate) fn want_present(&self) -> Present {
        let known = lock(&self.live.shared.stage).series;
        self.live.begin_anew();
        Present(known)
    }

    /// The frame that was given out last is of the present that was asked for.
    pub(crate) const fn shows(&self, present: Present) -> bool {
        self.series > present.0
    }
}

/// The number of the last series from before somebody asked.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Present(u64);

/// Brings the frames from the phone.
struct Pump {
    device: Device,
    session: Weak<Session>,
    longest: u32,
    shared: Arc<Shared>,
    /// Somebody waits for the first frame.
    ready: Option<oneshot::Sender<()>>,
}

impl Pump {
    async fn run(mut self) {
        loop {
            let begun = Instant::now();
            let why = self.video().await;
            tracing::info!(%why, "the moving image has ended");
            if !self.device.wait(HICCUP).await {
                break;
            }
            if self.ready.is_some() || begun.elapsed() < Duration::from_secs(5) {
                // The phone is there but does not get anywhere with video.
                self.pictures().await;
                break;
            }
        }
        lock(&self.shared.stage).sender.take();
    }

    /// Passes on video until it ends, and tells why it did.
    async fn video(&mut self) -> String {
        let begun = Instant::now();
        let want = Want::Pictures { longest: self.longest };
        let mut scrcpy = match Scrcpy::start(&self.device, want).await {
            Ok(scrcpy) => scrcpy,
            Err(error) => return error.to_string(),
        };
        let Some(orders) = scrcpy.orders() else { return "it takes no orders".into() };
        tracing::info!(after = ?begun.elapsed(), "the phone is about to show its screen");
        let shared = Arc::clone(&self.shared);
        let mut frames = Frames::default();
        let pictures = async {
            loop {
                let packet = if self.ready.is_some() {
                    match timeout(FIRST_FRAME, scrcpy.next()).await {
                        Ok(packet) => packet,
                        Err(_) => return "the first frame did not come".to_owned(),
                    }
                } else {
                    scrcpy.next().await
                };
                match packet {
                    Ok(packet) => {
                        if matches!(packet, Packet::Size(_)) {
                            shared.new_series();
                        }
                        if let Some(frame) = frames.build(packet) {
                            self.shared.show(frame);
                            if let Some(ready) = self.ready.take() {
                                tracing::info!(after = ?begun.elapsed(), "the first picture has come");
                                let _ = ready.send(());
                            }
                        }
                    }
                    Err(error) => return error.to_string(),
                }
            }
        };
        tokio::select! {
            why = pictures => why,
            why = renew(orders, &shared) => why,
        }
    }

    /// Takes pictures one by one.
    async fn pictures(&mut self) {
        loop {
            let Some(session) = self.session.upgrade() else { return };
            let next = Instant::now() + SLOW_FRAME;
            // Not even taken while there is a curtain.
            if self.shared.curtains.load(Ordering::SeqCst) == 0 {
                let (picture, micros) = match session.picture_with_time(self.longest).await {
                    Ok(taken) => taken,
                    Err(error) => {
                        tracing::info!(%error, "there are no more pictures");
                        return;
                    }
                };
                self.shared.new_series(); // Each one shows the present.
                self.shared.show(Frame {
                    kind: FrameKind::Jpeg,
                    key: true,
                    size: picture.size,
                    micros,
                    bytes: picture.bytes.into(),
                });
                if let Some(ready) = self.ready.take() {
                    let _ = ready.send(());
                }
            }
            drop(session);
            tokio::time::sleep_until(next).await;
        }
    }
}

/// Orders a new series of pictures whenever somebody wants one.
async fn renew(mut orders: Orders, shared: &Shared) -> String {
    loop {
        shared.anew.notified().await;
        if let Err(error) = orders.begin_anew().await {
            return error.to_string();
        }
    }
}

/// Makes frames of what comes from the phone.
#[derive(Debug, Default)]
struct Frames {
    size: Size,
    config: Vec<u8>,
}

impl Frames {
    fn build(&mut self, packet: Packet) -> Option<Frame> {
        match packet {
            Packet::Size(size) => {
                self.size = size;
                None
            }
            Packet::Config(config) => {
                self.config = config;
                None
            }
            Packet::Media { micros, key, bytes } => {
                let bytes = if key { [self.config.as_slice(), &bytes].concat() } else { bytes };
                Some(Frame { kind: FrameKind::H264, key, size: self.size, micros, bytes: bytes.into() })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(number: u64, key: bool) -> Frame {
        let size = Size { width: 720, height: 1520 };
        Frame { kind: FrameKind::H264, key, size, micros: number, bytes: [].into() }
    }

    fn live() -> (Arc<Live>, Arc<Shared>) {
        let shared = Arc::new(Shared {
            stage: Mutex::new(Stage { sender: Some(broadcast::channel(4).0), series: 0, recent: Vec::new() }),
            anew: Notify::new(),
            curtains: Arc::default(),
        });
        let pump = tokio::spawn(std::future::pending::<()>()).abort_handle();
        (Arc::new(Live { shared: Arc::clone(&shared), pump }), shared)
    }

    async fn numbers(viewer: &mut Viewer, count: usize) -> Vec<u64> {
        let mut numbers = Vec::new();
        for _ in 0..count {
            numbers.push(viewer.next().await.unwrap().micros);
        }
        numbers
    }

    #[tokio::test]
    async fn whoever_joins_late_sees_what_is_on_a_still_screen() {
        let (live, shared) = live();
        for number in 0..5 {
            shared.show(frame(number, number % 3 == 0));
        }
        let mut viewer = live.join();
        assert_eq!(numbers(&mut viewer, 2).await, [3, 4]);
        shared.show(frame(5, false));
        assert_eq!(numbers(&mut viewer, 1).await, [5]);
    }

    #[tokio::test]
    async fn a_film_shows_nothing_from_before_it_began() {
        let (live, shared) = live();
        shared.show(frame(0, true));
        let mut film = live.join();
        shared.show(frame(1, false));
        shared.show(frame(8, true)); // Stands alone, but was made before, and only comes late.
        shared.show(frame(11, false)); // Is new, but builds on what is old.
        shared.show(frame(12, true));
        assert_eq!(film.first_since(10).await.unwrap().micros, 12);
        shared.show(frame(13, false));
        assert_eq!(numbers(&mut film, 1).await, [13]);
    }

    #[tokio::test]
    async fn a_still_screen_is_asked_again_if_it_was_too_quick() {
        let (live, shared) = live();
        let phone = Arc::clone(&shared);
        tokio::spawn(async move {
            for number in [6, 9, 12] {
                phone.anew.notified().await;
                phone.show(frame(number, true));
            }
        });
        let mut film = live.join();
        let first = timeout(Duration::from_secs(5), film.first_since(10)).await;
        assert_eq!(first.expect("it waits for ever").unwrap().micros, 12);
    }

    #[tokio::test]
    async fn whoever_is_too_slow_goes_on_with_the_present() {
        let (live, shared) = live();
        let mut slow = live.join();
        for number in 0..20 {
            shared.show(frame(number, number % 9 == 0));
        }
        assert_eq!(numbers(&mut slow, 2).await, [18, 19]);
    }

    #[tokio::test]
    async fn nothing_is_seen_behind_a_curtain_nor_afterwards() {
        let (live, shared) = live();
        let mut viewer = Arc::clone(&live).join();
        shared.show(frame(0, true));
        shared.curtains.fetch_add(1, Ordering::SeqCst);
        shared.show(frame(1, true));
        shared.show(frame(2, false));
        shared.curtains.fetch_sub(1, Ordering::SeqCst);
        shared.show(frame(3, false)); // Builds on what was hidden.
        shared.show(frame(4, true));
        assert_eq!(numbers(&mut viewer, 2).await, [0, 4]);
        assert_eq!(numbers(&mut live.join(), 1).await, [4]);
    }

    #[tokio::test]
    async fn catching_up_goes_on_until_a_picture_of_the_present_has_come() {
        let (live, shared) = live();
        let mut viewer = Arc::clone(&live).join();
        shared.show(frame(0, true));
        let phone = Arc::clone(&shared);
        tokio::spawn(async move {
            phone.anew.notified().await;
            phone.show(frame(1, false)); // What the encoder still had.
            phone.show(frame(2, true)); // A usual frame that stands alone, but of the same series.
            phone.new_series();
            phone.show(frame(3, true));
            phone.show(frame(4, false));
        });
        let present = viewer.want_present();
        let mut seen = Vec::new();
        while !viewer.shows(present) {
            seen.push(viewer.next().await.unwrap().micros);
        }
        assert_eq!(seen, [0, 1, 2, 3]);
    }

    #[tokio::test]
    async fn the_end_is_told_to_everybody() {
        let (live, shared) = live();
        let mut viewer = Arc::clone(&live).join();
        lock(&shared.stage).sender.take();
        assert!(viewer.next().await.is_none());
        assert!(!live.is_running());
        assert!(live.join().next().await.is_none());
    }

    #[test]
    fn parameter_sets_come_before_every_frame_that_stands_alone() {
        let mut frames = Frames::default();
        assert!(frames.build(Packet::Size(Size { width: 720, height: 1520 })).is_none());
        assert!(frames.build(Packet::Config(vec![1, 2])).is_none());
        let first = frames.build(Packet::Media { micros: 7, key: true, bytes: vec![3] }).unwrap();
        assert_eq!((&*first.bytes, first.size.height), ([1, 2, 3].as_slice(), 1520));
        let next = frames.build(Packet::Media { micros: 8, key: false, bytes: vec![4] }).unwrap();
        assert_eq!(&*next.bytes, [4]);
    }
}
