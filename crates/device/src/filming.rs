//! Keeping the moving image as a film.

use std::{
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
    time::Duration,
};

use serde_json::json;
use tactotum_adb::Device;
use tactotum_film::{Packing, Writer};
use tokio::{
    sync::{mpsc, oneshot},
    task::JoinHandle,
    time::{Instant, timeout},
};

use crate::{
    Frame, FrameKind, Session, Trouble, Viewer,
    scrcpy::{Packet, Scrcpy, Want},
};

/// The longer side of a film. Enough to read everything, and a minute takes a few megabytes at most.
const LONGEST: u32 = 1280;

/// From this version of Android on, the phone can be heard here and there at the same time.
pub(crate) const SOUND_SINCE: u32 = 33;

/// A phone answers the wish for a new series of pictures within a moment.
const FIRST_FRAME: Duration = Duration::from_secs(30);

/// The end of a film may wait for so long until the phone shows how it looks now.
const LAST_PICTURE: Duration = Duration::from_secs(3);

/// Android times a picture by when it is going to be seen, so one from just before now may seem to be from just after.
/// In microseconds.
const SHOWN_AHEAD: u64 = 50_000;

/// The time from a tap to the picture that shows it.
const MOMENT: Duration = Duration::from_millis(150);

/// The writer looks at the clock when nothing has come for so long.
const TICK: Duration = Duration::from_millis(500);

/// Is ready to film, or will be in a moment. Keeps nothing and shows nothing to anybody. Without
/// [`Camera::film`] there is no film.
#[derive(Debug)]
pub struct Camera {
    session: Arc<Session>,
    ready: JoinHandle<Result<Viewer, Trouble>>,
}

impl Camera {
    /// Gets ready in the background.
    pub(crate) fn new(session: &Arc<Session>) -> Self {
        let own = Arc::clone(session);
        let ready = tokio::spawn(async move { own.studio().view(&own, LONGEST).await });
        Self { session: Arc::clone(session), ready }
    }

    /// Films from now on, with the phone's sound if wanted and possible. The film begins with the first picture that
    /// the phone makes after this call; whatever was to be seen before is not on it. Comes back at once.
    pub fn film(self, to: &Path, sound: bool) -> Filming {
        let (begun, (stop, stopped)) = (Arc::default(), oneshot::channel());
        let work = film(self, to.to_owned(), sound, Arc::clone(&begun), stopped);
        Filming { path: to.to_owned(), begun, stop, work: tokio::spawn(work) }
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        self.ready.abort(); // Does nothing if it is ready.
    }
}

/// The screen is being filmed. The file can be played at any time, even if this computer loses its power now.
/// Dropping it ends the film as well.
#[derive(Debug)]
pub struct Filming {
    path: PathBuf,
    /// When the first picture came. Nobody has to wait for it.
    begun: Arc<OnceLock<Instant>>,
    stop: oneshot::Sender<()>,
    work: JoinHandle<Result<Filmed, Trouble>>,
}

/// A finished film.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filmed {
    /// Where it is.
    pub path: PathBuf,
    /// How long it is.
    pub length: Duration,
    /// How large the file is.
    pub bytes: u64,
}

enum Piece {
    Frame(Frame),
    SoundIs(Vec<u8>),
    Sound {
        micros: u64,
        bytes: Vec<u8>,
    },
    /// That was all.
    End,
}

impl Filming {
    /// Where it is, as soon as the first picture has come.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// How far the film is now, for [`Step::at_millis`](tactotum_core::run::Step). Zero until the first picture has
    /// come.
    pub fn position(&self) -> Duration {
        self.begun.get().map_or(Duration::ZERO, Instant::elapsed)
    }

    /// Ends the film with a picture of how the phone looks now. So this comes before the phone is locked. Takes a moment,
    /// and at most a few seconds. Whatever went wrong on the way is told here.
    pub async fn finish(self) -> Result<Filmed, Trouble> {
        let _ = self.stop.send(()); // It may have ended already, because the phone is gone.
        self.work.await.map_err(|error| Trouble::Other(format!("the film was lost: {error}")))?
    }
}

/// Films until somebody says stop.
async fn film(
    mut camera: Camera,
    path: PathBuf,
    sound: bool,
    begun: Arc<OnceLock<Instant>>,
    mut stop: oneshot::Receiver<()>,
) -> Result<Filmed, Trouble> {
    let session = Arc::clone(&camera.session);
    let first = async {
        let (now, _): (u64, _) = session.question("clock", json!({})).await?;
        let ready = (&mut camera.ready).await;
        let mut viewer = ready.map_err(|error| Trouble::Other(format!("the camera is lost: {error}")))??;
        let first = timeout(FIRST_FRAME, viewer.first_since(now + SHOWN_AHEAD))
            .await
            .map_err(|_| Trouble::Other("the phone does not show its screen".into()))?
            .ok_or(Trouble::NotConnected)?;
        Ok::<_, Trouble>((viewer, first))
    };
    tokio::pin!(first);
    let mut is_over = false;
    let (mut viewer, first) = tokio::select! {
        first = &mut first => first?,
        // It was over quickly, or the phone is slow. A film of the end is better than none.
        _ = &mut stop => {
            is_over = true;
            timeout(LAST_PICTURE, first)
                .await
                .map_err(|_| Trouble::Other("it was over before the phone showed its screen".into()))??
        }
    };
    let (begun, zero) = (*begun.get_or_init(Instant::now), first.micros);
    let (pieces, received) = mpsc::channel(256);
    let _ = pieces.send(Piece::Frame(first)).await; // The channel is empty and open.
    if sound && session.phone().api >= SOUND_SINCE {
        tokio::spawn(hear(session.device().clone(), pieces.clone()));
    }
    let writer = tokio::task::spawn_blocking(move || write(&path, zero, begun, received));
    if !is_over {
        pass_on(&mut viewer, &pieces, stop).await;
    }
    end_well(&mut viewer, &pieces).await;
    let _ = pieces.send(Piece::End).await; // Otherwise the writer has given up already, and says why.
    writer.await.map_err(|error| Trouble::Other(format!("the film was lost: {error}")))?
}

/// Hands frames to the writer until somebody says stop.
async fn pass_on(viewer: &mut Viewer, pieces: &mpsc::Sender<Piece>, mut stop: oneshot::Receiver<()>) {
    loop {
        tokio::select! {
            _ = &mut stop => return,
            frame = viewer.next() => {
                let Some(frame) = frame else { return };
                if pieces.send(Piece::Frame(frame)).await.is_err() {
                    return;
                }
            }
        }
    }
}

/// Hands the last frames to the writer.
async fn end_well(viewer: &mut Viewer, pieces: &mpsc::Sender<Piece>) {
    // The last picture is the one that people want to see: what came of it. A slow phone still has it.
    let present = viewer.want_present();
    let last = async {
        while !viewer.shows(present)
            && let Some(frame) = viewer.next().await
            && pieces.send(Piece::Frame(frame)).await.is_ok()
        {}
    };
    if timeout(LAST_PICTURE, last).await.is_err() {
        tracing::warn!("the phone is too slow, so the film may lack its end");
    }
    // What was done a moment ago may still be on its way to the screen.
    let rest = async {
        while let Some(frame) = viewer.next().await
            && pieces.send(Piece::Frame(frame)).await.is_ok()
        {}
    };
    let _ = timeout(MOMENT, rest).await;
}

/// Hands sound to the writer until there is no writer any more. A film without sound is better than none.
async fn hear(device: Device, pieces: mpsc::Sender<Piece>) {
    let mut scrcpy = match Scrcpy::start(&device, Want::Sound).await {
        Ok(scrcpy) => scrcpy,
        Err(error) => return tracing::warn!(%error, "the film has no sound"),
    };
    loop {
        let packet = tokio::select! {
            packet = scrcpy.next() => packet,
            () = pieces.closed() => return,
        };
        let piece = match packet {
            Ok(Packet::Config(config)) => Piece::SoundIs(config),
            Ok(Packet::Media { micros, bytes, .. }) => Piece::Sound { micros, bytes },
            Ok(Packet::Size(_)) => continue,
            Err(error) => return tracing::warn!(%error, "the sound has ended"),
        };
        if pieces.send(piece).await.is_err() {
            return;
        }
    }
}

/// Writes the film, on a thread that may wait for the disk.
fn write(
    path: &Path,
    zero: u64,
    begun: Instant,
    mut pieces: mpsc::Receiver<Piece>,
) -> Result<Filmed, Trouble> {
    let trouble =
        |error: tactotum_film::Error| Trouble::Other(format!("the film cannot be written: {error}"));
    let since = |micros: u64| Duration::from_micros(micros.saturating_sub(zero));
    let runtime = tokio::runtime::Handle::current();
    let mut film = Writer::new(path);
    loop {
        match runtime.block_on(async { timeout(TICK, pieces.recv()).await }) {
            Ok(Some(Piece::Frame(frame))) => {
                let packing = match frame.kind {
                    FrameKind::H264 => Packing::H264,
                    FrameKind::Jpeg => Packing::Jpeg,
                };
                film.frame(&tactotum_film::Frame {
                    at: since(frame.micros),
                    packing,
                    key: frame.key,
                    width: frame.size.width.clamp(0, i32::from(u16::MAX)) as u16,
                    height: frame.size.height.clamp(0, i32::from(u16::MAX)) as u16,
                    bytes: &frame.bytes,
                })
                .map_err(trouble)?;
            }
            Ok(Some(Piece::SoundIs(config))) => film.sound_is(&config),
            Ok(Some(Piece::Sound { micros, bytes })) if micros >= zero => film.sound(since(micros), &bytes),
            Ok(Some(Piece::Sound { .. })) => {} // From before the first frame.
            Ok(None | Some(Piece::End)) => break,
            Err(_) => film.time_is(begun.elapsed()).map_err(trouble)?,
        }
    }
    let summary = film.finish(begun.elapsed()).map_err(trouble)?;
    Ok(Filmed { path: path.to_owned(), length: summary.length, bytes: summary.bytes })
}
