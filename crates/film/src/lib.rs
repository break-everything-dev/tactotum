//! Films of the phone's screen: MP4 files that can be played even if the computer loses its power in the middle.
//!
//! While a film is being made it is *fragmented*: every second or so, a piece is added that describes itself, so
//! whatever has reached the disk can be played. When it is finished, a table of contents for the whole film is put
//! at the end, and the head is changed so that the pieces look like one block of data. From then on it is an
//! ordinary MP4 file in which every player can jump about. Nothing is copied or encoded again.
//!
//! A phone sends a frame only when something moves, so frames last as long as they last, up to minutes. Its size
//! changes when it is turned. Both are written down as they are.

mod boxes;
mod describe;
mod h264;
mod reader;
mod writer;

use std::{io, time::Duration};

pub use reader::{Film, SoundTrack};
pub use writer::{Summary, Writer};

/// How a picture is packed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Packing {
    /// H.264 in Annex B form.
    H264,
    /// JPEG. Every picture can be shown alone.
    Jpeg,
}

/// One frame, for writing.
#[derive(Debug, Clone, Copy)]
pub struct Frame<'a> {
    /// When it is shown, since the beginning of the film.
    pub at: Duration,
    /// How it is packed.
    pub packing: Packing,
    /// It can be shown without anything before it.
    pub key: bool,
    /// Width in pixels.
    pub width: u16,
    /// Height in pixels.
    pub height: u16,
    /// The packed picture. For H.264, the parameter sets come before every frame that can be shown alone.
    pub bytes: &'a [u8],
}

/// One frame, in the list of a film that is being read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sample {
    /// When it is shown, since the beginning of the film.
    pub at: Duration,
    /// How long it is shown.
    pub lasts: Duration,
    /// It can be shown without anything before it.
    pub key: bool,
    /// How it is packed.
    pub packing: Packing,
    /// Width in pixels.
    pub width: u16,
    /// Height in pixels.
    pub height: u16,
}

/// What can go wrong with a film.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The file cannot be read or written.
    #[error(transparent)]
    Io(#[from] io::Error),
    /// This is not a film, or not one of ours.
    #[error("this is not a film that we can read: {0}")]
    NotAFilm(&'static str),
    /// There is no such frame.
    #[error("the film has no frame {0}")]
    NoSuchFrame(usize),
    /// Nothing was filmed.
    #[error("nothing has been filmed")]
    Empty,
}

/// How finely time is counted for pictures: the usual one for video.
const PICTURE_CLOCK: u32 = 90_000;

fn to_ticks(time: Duration, clock: u32) -> u64 {
    (time.as_nanos() * u128::from(clock) / 1_000_000_000) as u64
}

fn from_ticks(ticks: u64, clock: u32) -> Duration {
    Duration::from_nanos((u128::from(ticks) * 1_000_000_000 / u128::from(clock.max(1))) as u64)
}
