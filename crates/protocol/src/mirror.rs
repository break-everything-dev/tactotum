//! The moving image of a phone's screen, on a connection of its own.
//!
//! After [`Request::Mirror`](crate::Request::Mirror) has been answered, the service sends frames: a header of
//! [`HEADER`] bytes, then as many bytes as it says. The client sends nothing and hangs up when it has seen enough.
//!
//! ```text
//! byte 0       kind, see [`Kind`]
//! byte 1       1 if this can be shown without anything before it
//! bytes 2-3    width in pixels, the higher byte first
//! bytes 4-5    height
//! bytes 6-13   time since the beginning in microseconds
//! bytes 14-17  how many bytes follow
//! ```

/// How long the header is.
pub const HEADER: usize = 18;

/// What a frame contains.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    /// H.264 in Annex B form. Parameter sets come before every frame that can be shown alone.
    H264 = 1,
    /// A whole picture, for clients without a decoder, a few each second.
    Jpeg = 2,
}

/// What stands before the bytes of a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    /// What follows.
    pub kind: Kind,
    /// It can be shown without anything before it.
    pub key: bool,
    /// Width in pixels.
    pub width: u16,
    /// Height in pixels.
    pub height: u16,
    /// Time since the beginning, in microseconds.
    pub micros: u64,
    /// How many bytes follow.
    pub length: u32,
}

impl Header {
    /// Packs it.
    pub fn to_bytes(self) -> [u8; HEADER] {
        let mut bytes = [0; HEADER];
        bytes[0] = self.kind as u8;
        bytes[1] = u8::from(self.key);
        bytes[2..4].copy_from_slice(&self.width.to_be_bytes());
        bytes[4..6].copy_from_slice(&self.height.to_be_bytes());
        bytes[6..14].copy_from_slice(&self.micros.to_be_bytes());
        bytes[14..18].copy_from_slice(&self.length.to_be_bytes());
        bytes
    }

    /// Unpacks it, or `None` if this is not a header.
    pub fn from_bytes(bytes: &[u8; HEADER]) -> Option<Self> {
        let kind = match bytes[0] {
            1 => Kind::H264,
            2 => Kind::Jpeg,
            _ => return None,
        };
        let short = |at: usize| u16::from_be_bytes([bytes[at], bytes[at + 1]]);
        Some(Self {
            kind,
            key: bytes[1] == 1,
            width: short(2),
            height: short(4),
            micros: u64::from_be_bytes(bytes[6..14].try_into().ok()?),
            length: u32::from_be_bytes(bytes[14..18].try_into().ok()?),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_header_survives_the_journey() {
        let header = Header {
            kind: Kind::H264,
            key: true,
            width: 1080,
            height: 2400,
            micros: 1 << 40,
            length: 70_000,
        };
        assert_eq!(Header::from_bytes(&header.to_bytes()), Some(header));
        assert_eq!(Header::from_bytes(&[9; HEADER]), None);
    }
}
