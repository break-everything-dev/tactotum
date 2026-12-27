//! Moving pictures: the phone as it is now, and films of what was done.
//!
//! Decoding happens on threads of its own. What comes out is only ever the newest picture: if the window is slower
//! than the phone, those in between are left out.

mod decode;
mod film;
mod live;

use std::sync::{Arc, Mutex, PoisonError};

pub use decode::available;
pub use film::{Played, Player};
pub use live::{Live, Seen};

/// One picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// Its width in pixels, or zero if only the file knows.
    pub width: i32,
    /// Its height in pixels.
    pub height: i32,
    /// What it is made of.
    pub content: Content,
}

/// What a picture is made of.
#[derive(Clone, PartialEq, Eq)]
pub enum Content {
    /// Four bytes for each pixel: red, green, blue, and one that does not count.
    Pixels(Vec<u8>),
    /// A file in a format that Qt can read.
    File(Vec<u8>),
}

impl std::fmt::Debug for Content {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (kind, bytes) = match self {
            Self::Pixels(bytes) => ("Pixels", bytes),
            Self::File(bytes) => ("File", bytes),
        };
        write!(f, "{kind}({} bytes)", bytes.len())
    }
}

/// A place for one picture. Whoever puts one in replaces the one that nobody has taken yet.
#[derive(Debug, Clone, Default)]
pub struct Newest(Arc<Mutex<Option<Picture>>>);

impl Newest {
    /// Puts a picture in, and says whether the place was empty, so that somebody has to be told.
    pub fn put(&self, picture: Picture) -> bool {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).replace(picture).is_none()
    }

    /// Takes it out.
    pub fn take(&self) -> Option<Picture> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}
