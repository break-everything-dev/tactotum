//! What stands in the head of a film: its tracks and how they are packed.

use crate::{PICTURE_CLOCK, Packing, boxes::Builder};

/// The whole film counts in milliseconds; each track has a finer clock of its own.
pub(crate) const FILM_CLOCK: u32 = 1000;

pub(crate) const PICTURES: u32 = 1;
pub(crate) const SOUND: u32 = 2;

/// AAC always packs so many values at once.
pub(crate) const SOUND_FRAME: u32 = 1024;

/// How pictures are packed. There is a new one whenever the phone has been turned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PictureKind {
    pub packing: Packing,
    pub width: u16,
    pub height: u16,
    /// `avcC` for H.264, nothing for JPEG.
    pub parameters: Vec<u8>,
}

/// How the sound is packed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SoundKind {
    pub rate: u32,
    pub channels: u16,
    /// What AAC calls its "audio specific config".
    pub config: Vec<u8>,
}

impl SoundKind {
    /// Reads the rate and the channels from AAC's own description.
    pub fn from_config(config: &[u8]) -> Option<Self> {
        const RATES: [u32; 13] = [
            96_000, 88_200, 64_000, 48_000, 44_100, 32_000, 24_000, 22_050, 16_000, 12_000, 11_025, 8_000,
            7_350,
        ];
        let bits = u16::from_be_bytes(config.get(..2)?.try_into().ok()?);
        let rate = *RATES.get(usize::from(bits >> 7 & 0xf))?;
        let channels = bits >> 3 & 0xf;
        (1..=7).contains(&channels).then(|| Self { rate, channels, config: config.to_vec() })
    }
}

const UNTURNED: [u32; 9] = [0x1_0000, 0, 0, 0, 0x1_0000, 0, 0, 0, 0x4000_0000];

pub(crate) fn file_type(out: &mut Builder) {
    out.put(*b"ftyp", |ftyp| {
        ftyp.raw(b"isom").u32(0x200).raw(b"isomiso6iso2avc1mp41");
    });
}

pub(crate) fn film_head(out: &mut Builder, millis: u64) {
    out.put_full(*b"mvhd", 1, 0, |mvhd| {
        // When it was made is nobody's business but the file system's.
        mvhd.u64(0).u64(0).u32(FILM_CLOCK).u64(millis);
        mvhd.u32(0x1_0000).u16(0x100).zeros(10);
        for number in UNTURNED {
            mvhd.u32(number);
        }
        mvhd.zeros(24).u32(SOUND + 1);
    });
}

/// A track without its table.
pub(crate) struct Track<'a> {
    pub kinds: Kinds<'a>,
    /// In [`FILM_CLOCK`].
    pub millis: u64,
    /// In the clock of the track.
    pub ticks: u64,
    /// The track begins so much later than the film, in [`FILM_CLOCK`].
    pub late: u64,
}

pub(crate) enum Kinds<'a> {
    Pictures(&'a [PictureKind]),
    Sound(&'a SoundKind),
}

impl Track<'_> {
    const fn clock(&self) -> u32 {
        match self.kinds {
            Kinds::Pictures(_) => PICTURE_CLOCK,
            Kinds::Sound(kind) => kind.rate,
        }
    }

    /// Writes the track. `table` adds what comes after the descriptions: where each sample is.
    pub fn write(&self, out: &mut Builder, table: impl FnOnce(&mut Builder)) {
        let (id, volume, width, height) = match self.kinds {
            Kinds::Pictures(kinds) => {
                let (width, height) = kinds.first().map_or((0, 0), |kind| (kind.width, kind.height));
                (PICTURES, 0, width, height)
            }
            Kinds::Sound(_) => (SOUND, 0x100, 0, 0),
        };
        out.put(*b"trak", |trak| {
            trak.put_full(*b"tkhd", 1, 3, |tkhd| {
                tkhd.u64(0).u64(0).u32(id).u32(0).u64(self.millis).zeros(8);
                tkhd.u16(0).u16(0).u16(volume).u16(0);
                for number in UNTURNED {
                    tkhd.u32(number);
                }
                tkhd.u32(u32::from(width) << 16).u32(u32::from(height) << 16);
            });
            if self.late > 0 {
                trak.put(*b"edts", |edts| {
                    edts.put_full(*b"elst", 1, 0, |elst| {
                        elst.u32(2).u64(self.late).u64(u64::MAX).u32(0x1_0000); // First nothing …
                        elst.u64(self.millis.saturating_sub(self.late)).u64(0).u32(0x1_0000); // … then all of it.
                    });
                });
            }
            trak.put(*b"mdia", |mdia| {
                mdia.put_full(*b"mdhd", 1, 0, |mdhd| {
                    mdhd.u64(0).u64(0).u32(self.clock()).u64(self.ticks).u16(0x55c4).u16(0); // "und"
                });
                let handler = if matches!(self.kinds, Kinds::Pictures(_)) { b"vide" } else { b"soun" };
                mdia.put_full(*b"hdlr", 0, 0, |hdlr| {
                    hdlr.u32(0).raw(handler).zeros(12).u8(0);
                });
                mdia.put(*b"minf", |minf| {
                    match self.kinds {
                        Kinds::Pictures(_) => minf.put_full(*b"vmhd", 0, 1, |vmhd| {
                            vmhd.zeros(8);
                        }),
                        Kinds::Sound(_) => minf.put_full(*b"smhd", 0, 0, |smhd| {
                            smhd.zeros(4);
                        }),
                    };
                    minf.put(*b"dinf", |dinf| {
                        dinf.put_full(*b"dref", 0, 0, |dref| {
                            dref.u32(1).put_full(*b"url ", 0, 1, |_| {}); // In this very file.
                        });
                    });
                    minf.put(*b"stbl", |stbl| {
                        self.describe(stbl);
                        table(stbl);
                    });
                });
            });
        });
    }

    fn describe(&self, out: &mut Builder) {
        out.put_full(*b"stsd", 0, 0, |stsd| match self.kinds {
            Kinds::Pictures(kinds) => {
                stsd.u32(kinds.len() as u32);
                for kind in kinds {
                    describe_pictures(stsd, kind);
                }
            }
            Kinds::Sound(kind) => {
                stsd.u32(1);
                describe_sound(stsd, kind);
            }
        });
    }
}

fn describe_pictures(out: &mut Builder, kind: &PictureKind) {
    let name = if kind.packing == Packing::H264 { *b"avc1" } else { *b"mp4v" };
    out.put(name, |entry| {
        entry.zeros(6).u16(1).zeros(16);
        entry.u16(kind.width).u16(kind.height).u32(0x48_0000).u32(0x48_0000).u32(0).u16(1);
        entry.zeros(32).u16(24).u16(0xffff);
        match kind.packing {
            Packing::H264 => entry.put(*b"avcC", |avcc| {
                avcc.raw(&kind.parameters);
            }),
            Packing::Jpeg => entry.put_full(*b"esds", 0, 0, |esds| {
                stream(esds, 0x6c, 0x11, &[]);
            }),
        };
    });
}

fn describe_sound(out: &mut Builder, kind: &SoundKind) {
    out.put(*b"mp4a", |entry| {
        entry.zeros(6).u16(1).zeros(8);
        entry.u16(kind.channels).u16(16).u32(0).u32(kind.rate << 16);
        entry.put_full(*b"esds", 0, 0, |esds| {
            stream(esds, 0x40, 0x15, &kind.config);
        });
    });
}

/// How MPEG-4 describes a stream: descriptors within descriptors, each with a number and a length.
fn stream(out: &mut Builder, packing: u8, kind: u8, config: &[u8]) {
    let with_config = if config.is_empty() { 0 } else { 2 + config.len() as u8 };
    let decoder = 13 + with_config;
    out.u8(3).u8(3 + 2 + decoder + 3).u16(0).u8(0);
    out.u8(4).u8(decoder).u8(packing).u8(kind).zeros(3).u32(0).u32(0);
    if !config.is_empty() {
        out.u8(5).u8(config.len() as u8).raw(config);
    }
    out.u8(6).u8(1).u8(2);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_description_of_aac_is_understood() {
        // AAC-LC, 48 kHz, stereo.
        let kind = SoundKind::from_config(&[0x11, 0x90]).unwrap();
        assert_eq!((kind.rate, kind.channels), (48_000, 2));
        assert_eq!(SoundKind::from_config(&[0x11]), None);
        assert_eq!(SoundKind::from_config(&[0xff, 0xff]), None);
    }
}
