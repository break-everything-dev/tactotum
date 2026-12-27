//! H.264, decoded by the library `OpenH264` of the system, if it has one.
//!
//! We bring no decoder along: H.264 is patented, and Cisco pays only for the library that comes from them or from a
//! distribution. `docs/window.md` says how to get it. Without it everything works with single pictures.

use std::sync::OnceLock;

use openh264::OpenH264API;
use openh264::decoder::{Decoder as OpenH264, DecoderConfig};
use openh264::formats::YUVSource as _;

use super::{Content, Picture};

/// The names under which distributions have it. The number changes when the interface does, and we know these.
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

pub(super) fn load() -> Option<OpenH264API> {
    NAMES.iter().find_map(|name| {
        // SAFETY: the name comes with a number that stands for the interface which the bindings were made for, and
        // the system looks for it where its own libraries are.
        #[allow(unsafe_code)]
        unsafe { OpenH264API::from_blob_path_unchecked(name) }.ok()
    })
}

#[cfg(test)]
mod tests {
    use openh264::encoder::{Encoder, EncoderConfig};
    use openh264::formats::{RgbSliceU8, YUVBuffer};

    use super::*;

    #[test]
    #[ignore = "needs the library libopenh264"]
    fn what_was_encoded_can_be_seen_again() {
        let (width, height) = (320, 640);
        let red: Vec<u8> = [200, 30, 40].repeat(width * height);
        let source = YUVBuffer::from_rgb_source(RgbSliceU8::new(&red, (width, height)));
        let mut encoder = Encoder::with_api_config(load().unwrap(), EncoderConfig::new()).unwrap();
        let frame = encoder.encode(&source).unwrap().to_vec();
        let mut decoder = Decoder::new().unwrap();
        assert_eq!(decoder.decode(b"nonsense"), None);
        let picture = decoder.decode(&frame).unwrap();
        assert_eq!((picture.width, picture.height), (320, 640));
        let Content::Pixels(pixels) = picture.content else { panic!("pixels") };
        let middle = &pixels[(320 * 320 + 160) * 4..][..3];
        assert!(middle[0] > 180 && middle[1] < 60 && middle[2] < 70, "{middle:?} is not red");
    }
}
