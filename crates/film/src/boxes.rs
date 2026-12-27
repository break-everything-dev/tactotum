//! The boxes that an MP4 file consists of: a length, a name of four letters, and what is in it.

use crate::Error;

/// Builds boxes within boxes.
#[derive(Debug, Default)]
pub(crate) struct Builder {
    pub bytes: Vec<u8>,
}

impl Builder {
    /// Adds a box and fills it.
    pub fn put(&mut self, name: [u8; 4], fill: impl FnOnce(&mut Self)) -> &mut Self {
        let start = self.bytes.len();
        self.u32(0).raw(&name);
        fill(self);
        let length = (self.bytes.len() - start) as u32;
        self.bytes[start..start + 4].copy_from_slice(&length.to_be_bytes());
        self
    }

    /// Adds a box that has a version and flags.
    pub fn put_full(
        &mut self,
        name: [u8; 4],
        version: u8,
        flags: u32,
        fill: impl FnOnce(&mut Self),
    ) -> &mut Self {
        self.put(name, |inner| {
            inner.u32(u32::from(version) << 24 | flags);
            fill(inner);
        })
    }

    pub fn raw(&mut self, bytes: &[u8]) -> &mut Self {
        self.bytes.extend_from_slice(bytes);
        self
    }

    pub fn zeros(&mut self, count: usize) -> &mut Self {
        self.bytes.resize(self.bytes.len() + count, 0);
        self
    }

    pub fn u8(&mut self, value: u8) -> &mut Self {
        self.raw(&[value])
    }

    pub fn u16(&mut self, value: u16) -> &mut Self {
        self.raw(&value.to_be_bytes())
    }

    pub fn u32(&mut self, value: u32) -> &mut Self {
        self.raw(&value.to_be_bytes())
    }

    pub fn u64(&mut self, value: u64) -> &mut Self {
        self.raw(&value.to_be_bytes())
    }
}

/// Reads numbers and boxes, and never beyond the end.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Slice<'a>(pub &'a [u8]);

const CUT_OFF: Error = Error::NotAFilm("a part of it is cut off");

impl<'a> Slice<'a> {
    pub fn take(&mut self, count: usize) -> Result<&'a [u8], Error> {
        if count > self.0.len() {
            return Err(CUT_OFF);
        }
        let (taken, rest) = self.0.split_at(count);
        self.0 = rest;
        Ok(taken)
    }

    pub fn u8(&mut self) -> Result<u8, Error> {
        Ok(self.take(1)?[0])
    }

    pub fn u16(&mut self) -> Result<u16, Error> {
        self.take(2)?.try_into().map(u16::from_be_bytes).map_err(|_| CUT_OFF)
    }

    pub fn u32(&mut self) -> Result<u32, Error> {
        self.take(4)?.try_into().map(u32::from_be_bytes).map_err(|_| CUT_OFF)
    }

    pub fn u64(&mut self) -> Result<u64, Error> {
        self.take(8)?.try_into().map(u64::from_be_bytes).map_err(|_| CUT_OFF)
    }

    /// The next box, or `None` at the end.
    pub fn next_box(&mut self) -> Result<Option<([u8; 4], Self)>, Error> {
        if self.0.len() < 8 {
            return Ok(None);
        }
        let length = self.u32()? as usize;
        let name = self.take(4)?.try_into().map_err(|_| CUT_OFF)?;
        let inner = self.take(length.checked_sub(8).ok_or(Error::NotAFilm("a box is too small"))?)?;
        Ok(Some((name, Slice(inner))))
    }

    /// The first box with a name.
    pub fn find(self, wanted: [u8; 4]) -> Result<Option<Self>, Error> {
        let mut rest = self;
        while let Some((name, inner)) = rest.next_box()? {
            if name == wanted {
                return Ok(Some(inner));
            }
        }
        Ok(None)
    }

    /// The box at the end of a path of names, which has to be there.
    pub fn at(self, path: &[[u8; 4]]) -> Result<Self, Error> {
        path.iter().try_fold(self, |inside, name| {
            inside.find(*name)?.ok_or(Error::NotAFilm("something that belongs in it is missing"))
        })
    }

    /// Version and flags of a full box.
    pub fn version(&mut self) -> Result<(u8, u32), Error> {
        let both = self.u32()?;
        Ok(((both >> 24) as u8, both & 0x00ff_ffff))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boxes_lie_within_boxes() {
        let mut builder = Builder::default();
        builder.put(*b"moov", |moov| {
            moov.put(*b"free", |_| {}).put_full(*b"mdhd", 1, 7, |mdhd| {
                mdhd.u16(0x0102);
            });
        });
        let mut mdhd = Slice(&builder.bytes).at(&[*b"moov", *b"mdhd"]).unwrap();
        assert_eq!(mdhd.version().unwrap(), (1, 7));
        assert_eq!(mdhd.u16().unwrap(), 0x0102);
        assert!(mdhd.u8().is_err(), "nothing is read beyond the end");
    }

    #[test]
    fn a_box_that_lies_about_its_length_is_refused() {
        assert!(Slice(b"\0\0\0\x04free").next_box().is_err());
        assert!(Slice(b"\0\0\xff\xfffree").next_box().is_err());
        assert!(Slice(b"\0\0").next_box().unwrap().is_none());
    }
}
