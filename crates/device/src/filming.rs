//! Keeping the moving image as a film.

use std::{path::Path, path::PathBuf, sync::Arc, time::Duration};

use tactotum_adb::Device;
use tactotum_film::{Packing, Writer};
use tokio::{
    sync::{mpsc, oneshot},
    task::JoinHandle,
    time::{Instant, timeout},
};

use crate::{
    Frame, FrameKind, Session, Trouble, Viewer,
    image::Studio,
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

/// The writer looks at the clock when nothing has come for so long.
const TICK: Duration = Duration::from_millis(500);

/// The screen is being filmed. The file can be played at any time, even if this computer loses its power now.
/// Dropping it ends the film as well.
#[derive(Debug)]
pub struct Filming {
    path: PathBuf,
    begun: Instant,
    stop: oneshot::Sender<()>,
    writer: JoinHandle<Result<Filmed, Trouble>>,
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
    /// Begins to film. Returns when the first frame is there.
    pub(crate) async fn begin(
        session: &Arc<Session>,
        studio: &Studio,
        to: &Path,
        sound: bool,
    ) -> Result<Self, Trouble> {
        let mut viewer = studio.view_from_now(session, LONGEST).await?;
        let first = timeout(FIRST_FRAME, viewer.next())
            .await
            .map_err(|_| Trouble::Other("the phone does not show its screen".into()))?
            .ok_or(Trouble::NotConnected)?;
        let begun = Instant::now();
        let zero = first.micros;
        let (pieces, received) = mpsc::channel(256);
        let _ = pieces.send(Piece::Frame(first)).await; // The channel is empty and open.
        if sound && session.phone().api >= SOUND_SINCE {
            tokio::spawn(hear(session.device().clone(), pieces.clone()));
        }
        let (stop, stopped) = oneshot::channel();
        tokio::spawn(collect(viewer, pieces, stopped));
        let path = to.to_owned();
        let place = path.clone();
        let writer = tokio::task::spawn_blocking(move || write(&place, zero, begun, received));
        Ok(Self { path, begun, stop, writer })
    }

    /// Where it is.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// How far the film is now, for [`Step::at_millis`](tactotum_core::run::Step).
    pub fn position(&self) -> Duration {
        self.begun.elapsed()
    }

    /// Ends the film with a picture of how the phone looks now. So this comes before the phone is locked. Takes a moment,
    /// and at most a few seconds.
    pub async fn finish(self) -> Result<Filmed, Trouble> {
        let _ = self.stop.send(()); // It may have ended already, because the phone is gone.
        self.writer.await.map_err(|error| Trouble::Other(format!("the film was lost: {error}")))?
    }
}

/// Hands frames to the writer until somebody says stop.
async fn collect(mut viewer: Viewer, pieces: mpsc::Sender<Piece>, mut stop: oneshot::Receiver<()>) {
    loop {
        tokio::select! {
            _ = &mut stop => break,
            frame = viewer.next() => {
                let Some(frame) = frame else { break };
                if pieces.send(Piece::Frame(frame)).await.is_err() {
                    return;
                }
            }
        }
    }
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
    let _ = pieces.send(Piece::End).await; // Otherwise the writer has given up already.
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
