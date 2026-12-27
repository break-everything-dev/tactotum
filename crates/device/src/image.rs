//! The moving image of the screen, for the film and for anybody who watches.

use std::sync::Arc;

use tactotum_core::screen::Size;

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

/// A piece of the phone's sound: AAC, by the same clock as the frames.
#[derive(Debug, Clone)]
pub struct Sound {
    /// The phone's clock in microseconds.
    pub micros: u64,
    /// The packed sound.
    pub bytes: Arc<[u8]>,
}

/// Somebody who watches the screen. Any number of them share one stream from the phone, which ends with the last.
#[derive(Debug)]
pub struct Viewer {}

impl Viewer {
    /// Waits for the next frame. The first one can always be shown alone. Whoever is too slow misses frames,
    /// and goes on with one that can be shown alone. `None` when the phone is gone.
    pub async fn next(&mut self) -> Option<Frame> {
        None
    }
}
