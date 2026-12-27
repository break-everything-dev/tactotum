//! H.264, decoded by the library `OpenH264` of the system, if it has one.
//!
//! We bring no decoder along: H.264 is patented, and Cisco pays only for the library that comes from them or from a
//! distribution. `docs/window.md` says how to get it. Without it everything works with single pictures.

use std::sync::OnceLock;

use openh264::OpenH264API;
use openh264::decoder::{Decoder as OpenH264, DecoderConfig};
use openh264::formats::YUVSource as _;

use super::{Content, Picture};

/// The names under which distributions have it. The number changes when the interface does. From 7 to 8 only what
/// belongs to encoding has changed, so never use an encoder from here.
const NAMES: [&str; 2] = ["libopenh264.so.8", "libopenh264.so.7"];

/// The longest side that we believe. Whatever claims to be larger is broken.
const LARGEST: usize = 8192;

/// Whether this computer can decode films and the moving image.
pub fn available() -> bool {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE.get_or_init(|| Decoder::new().is_some())
}

/// Turns frames into pictures.
pub struct Decoder(OpenH264);

impl Decoder {
    /// Loads the library. `None` if the system has none.
    pub fn new() -> Option<Self> {
        load().and_then(|api| OpenH264::with_api_config(api, DecoderConfig::new()).ok()).map(Self)
    }

    /// Decodes a frame in Annex B form. `None` if there is nothing to be seen yet, or if it is damaged: the next one
    /// that can be shown alone puts everything right again.
    pub fn decode(&mut self, frame: &[u8]) -> Option<Picture> {
        let decoded = self.0.decode(frame).ok()??;
        let (width, height) = decoded.dimensions();
        if width == 0 || height == 0 || width > LARGEST || height > LARGEST {
            return None;
        }
        let mut pixels = vec![0; width * height * 4];
        decoded.write_rgba8(&mut pixels);
        Some(Picture {
            width: width.try_into().ok()?,
            height: height.try_into().ok()?,
            content: Content::Pixels(pixels),
        })
    }
}

fn load() -> Option<OpenH264API> {
    NAMES.iter().find_map(|name| {
        // SAFETY: the number in the name stands for an interface whose decoder is the one that the bindings describe,
        // and the system looks for the file where its own libraries are.
        #[allow(unsafe_code)]
        unsafe { OpenH264API::from_blob_path_unchecked(name) }.ok()
    })
}

/// Six grey pictures of 160x320, each lighter than the one before. The first and the fourth can be shown alone.
#[cfg(test)]
pub(super) fn greys() -> Vec<&'static [u8]> {
    const FILM: &[u8] = include_bytes!("../../tests/films/greys.h264");
    let begins = |at: &usize| matches!(FILM[*at..], [0, 0, 0, 1, kind, ..] if matches!(kind & 31, 1 | 7));
    let mut cuts: Vec<usize> = (0..FILM.len()).filter(begins).collect();
    cuts.push(FILM.len());
    cuts.windows(2).map(|cut| &FILM[cut[0]..cut[1]]).collect()
}

/// How light the picture with this number in [`greys`] is.
#[cfg(test)]
pub(super) fn is_grey(picture: &Picture, number: usize) -> bool {
    let Content::Pixels(pixels) = &picture.content else { return false };
    let size = (picture.width, picture.height) == (160, 320);
    size && pixels.iter().enumerate().all(|(at, value)| {
        let wanted = if at % 4 == 3 { 255 } else { 40 * number + 20 };
        wanted.abs_diff(usize::from(*value)) < 6
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "needs the library libopenh264"]
    fn every_picture_of_a_film_can_be_seen() {
        let mut decoder = Decoder::new().unwrap();
        assert_eq!(decoder.decode(b"nonsense"), None);
        for (number, frame) in greys().into_iter().enumerate() {
            let picture = decoder.decode(frame).unwrap();
            assert!(is_grey(&picture, number), "picture {number}");
        }
    }
    /// Fedora installs a library of the same name that decodes nothing. `scripts/check-decoder.sh` runs this there, and
    /// then the command that is printed, after which the test above has to pass.
    #[test]
    #[ignore = "needs a Fedora that has only noopenh264"]
    #[allow(clippy::print_stdout, reason = "the script reads it")]
    fn the_stand_in_of_fedora_is_no_decoder() {
        assert!(load().is_some(), "the stand-in is there");
        assert!(!available());
        let system = std::fs::read_to_string("/etc/os-release").unwrap();
        println!("{}", crate::model::decoder::how_to_get(&system));
    }
}
