//! Reading a film back, whether it was finished or the power went in the middle.

use std::{fs::File, os::unix::fs::FileExt as _, path::Path, time::Duration};

use crate::{
    Error, Packing, Sample,
    boxes::Slice,
    describe::{FILM_CLOCK, PICTURES, SOUND, SoundKind},
    from_ticks, h264,
};

/// The table of a day of film is smaller than this.
const LARGEST_TABLE: u64 = 256 << 20;

/// No frame of a phone is larger.
const LARGEST_SAMPLE: u32 = 64 << 20;

#[derive(Debug, Clone, Copy, Default)]
struct Entry {
    at: u64,
    lasts: u64,
    offset: u64,
    size: u32,
    key: bool,
    kind: usize,
}

#[derive(Debug)]
struct Kind {
    packing: Packing,
    width: u16,
    height: u16,
    /// The parameter sets in Annex B form.
    parameters: Vec<u8>,
}

/// The sound of a film: AAC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundTrack {
    /// Values each second.
    pub rate: u32,
    /// One or two.
    pub channels: u16,
    /// What a decoder has to know first ("audio specific config").
    pub config: Vec<u8>,
    /// When each piece begins.
    pub starts: Vec<Duration>,
}

/// A film that can be read.
#[derive(Debug)]
pub struct Film {
    file: File,
    kinds: Vec<Kind>,
    entries: Vec<Entry>,
    samples: Vec<Sample>,
    length: Duration,
    sound: Option<SoundTrack>,
    sound_entries: Vec<Entry>,
}

/// A track as it stands in the head.
#[derive(Debug, Default)]
struct Track {
    id: u32,
    clock: u32,
    /// Begins so much later than the film, in the clock of the film.
    late: u64,
    kinds: Vec<Kind>,
    sound: Option<SoundKind>,
    entries: Vec<Entry>,
}

impl Film {
    /// Opens a film and reads its table of contents.
    pub fn open(path: &Path) -> Result<Self, Error> {
        let file = File::open(path)?;
        let length = file.metadata()?.len();
        let (mut tracks, mut at) = (Vec::new(), 0);
        while let Some((name, inner, next)) = outer_box(&file, at, length)? {
            match &name {
                b"moov" => tracks = read_head(&load(&file, inner, next)?)?,
                b"moof" => {
                    // The last piece may be cut off, and then its data is not there.
                    let data_is_there =
                        outer_box(&file, next, length)?.is_some_and(|(name, ..)| &name == b"mdat");
                    if data_is_there {
                        read_piece(&load(&file, inner, next)?, at, &mut tracks)?;
                    }
                }
                _ => {}
            }
            at = next;
        }
        Self::from_tracks(file, length, tracks)
    }

    fn from_tracks(file: File, size: u64, tracks: Vec<Track>) -> Result<Self, Error> {
        let (mut pictures, mut sound) = (None, None);
        for track in tracks {
            match track.id {
                PICTURES => pictures = Some(track),
                SOUND => sound = Some(track),
                _ => {}
            }
        }
        let pictures = pictures.ok_or(Error::NotAFilm("it has no pictures"))?;
        let (kinds, clock) = (pictures.kinds, pictures.clock);
        let is_there = |entry: &Entry| {
            entry.size <= LARGEST_SAMPLE && entry.offset.saturating_add(u64::from(entry.size)) <= size
        };
        let mut entries = pictures.entries;
        entries.retain(|entry| is_there(entry) && entry.kind < kinds.len());
        let next: Vec<u64> = entries.iter().skip(1).map(|entry| entry.at).collect();
        for (entry, next) in entries.iter_mut().zip(next) {
            entry.lasts = next.saturating_sub(entry.at); // A piece does not know when the next one begins.
        }
        let last = entries.last().ok_or(Error::Empty)?;
        let length = from_ticks(last.at + last.lasts, clock);
        let samples = entries
            .iter()
            .map(|entry| Sample {
                at: from_ticks(entry.at, clock),
                lasts: from_ticks(entry.lasts, clock),
                key: entry.key,
                packing: kinds[entry.kind].packing,
                width: kinds[entry.kind].width,
                height: kinds[entry.kind].height,
            })
            .collect();
        let mut sound_entries = Vec::new();
        let sound = sound.and_then(|mut track| {
            track.entries.retain(is_there);
            let kind = track.sound.filter(|_| !track.entries.is_empty())?;
            let late = from_ticks(track.late, FILM_CLOCK);
            let starts = track.entries.iter().map(|entry| late + from_ticks(entry.at, track.clock)).collect();
            sound_entries = track.entries;
            Some(SoundTrack { rate: kind.rate, channels: kind.channels, config: kind.config, starts })
        });
        Ok(Self { file, kinds, entries, samples, length, sound, sound_entries })
    }

    /// How long it is.
    pub const fn length(&self) -> Duration {
        self.length
    }

    /// All frames in order.
    pub fn samples(&self) -> &[Sample] {
        &self.samples
    }

    /// Which frame is shown at a time.
    pub fn shown_at(&self, time: Duration) -> usize {
        self.samples.partition_point(|sample| sample.at <= time).saturating_sub(1)
    }

    /// Where decoding has to begin to show a frame.
    pub fn begin_for(&self, frame: usize) -> usize {
        let mut before = self.samples.iter().take(frame.saturating_add(1));
        before.rposition(|sample| sample.key).unwrap_or(0)
    }

    /// One frame, ready for a decoder: H.264 in Annex B form with the parameter sets before every frame that can be
    /// shown alone, or a JPEG file.
    pub fn read(&self, frame: usize) -> Result<Vec<u8>, Error> {
        let entry = self.entries.get(frame).ok_or(Error::NoSuchFrame(frame))?;
        let kind = &self.kinds[entry.kind];
        let bytes = load(&self.file, entry.offset, entry.offset + u64::from(entry.size))?;
        if kind.packing == Packing::Jpeg {
            return Ok(bytes);
        }
        let missing = entry.key && !h264::has_parameters(&bytes);
        let mut out = if missing { kind.parameters.clone() } else { Vec::new() };
        h264::frame_in_annex_b(&bytes, &mut out);
        Ok(out)
    }

    /// The sound, if there is any.
    pub const fn sound(&self) -> Option<&SoundTrack> {
        self.sound.as_ref()
    }

    /// One piece of sound.
    pub fn read_sound(&self, piece: usize) -> Result<Vec<u8>, Error> {
        let entry = self.sound_entries.get(piece).ok_or(Error::NoSuchFrame(piece))?;
        load(&self.file, entry.offset, entry.offset + u64::from(entry.size))
    }
}

fn load(file: &File, from: u64, to: u64) -> Result<Vec<u8>, Error> {
    let length = to.saturating_sub(from);
    if length > LARGEST_TABLE {
        return Err(Error::NotAFilm("its table of contents is too large"));
    }
    let mut bytes = vec![0; length as usize];
    file.read_exact_at(&mut bytes, from)?;
    Ok(bytes)
}

/// The box at a place of the file: its name, where its content begins and where it ends. `None` at the end, or if
/// the rest is cut off.
#[allow(clippy::type_complexity)]
fn outer_box(file: &File, at: u64, size: u64) -> Result<Option<([u8; 4], u64, u64)>, Error> {
    if at.saturating_add(8) > size {
        return Ok(None);
    }
    let head = load(file, at, size.min(at + 16))?;
    let mut head = Slice(&head);
    let short = u64::from(head.u32()?);
    let mut name = [0; 4];
    name.copy_from_slice(head.take(4)?);
    let (inner, length) = if short == 1 { (at + 16, head.u64()?) } else { (at + 8, short) };
    let next = at.saturating_add(length);
    Ok((next >= inner && next <= size).then_some((name, inner, next)))
}

fn read_head(moov: &[u8]) -> Result<Vec<Track>, Error> {
    let (mut rest, mut tracks) = (Slice(moov), Vec::new());
    while let Some((name, trak)) = rest.next_box()? {
        if &name == b"trak" {
            tracks.push(read_track(trak)?);
        }
    }
    Ok(tracks)
}

fn read_track(entry: Slice<'_>) -> Result<Track, Error> {
    let mut track = Track::default();
    let mut tkhd = entry.at(&[*b"tkhd"])?;
    let (version, _) = tkhd.version()?;
    tkhd.take(if version == 1 { 16 } else { 8 })?;
    track.id = tkhd.u32()?;
    if let Some(edits) = entry.find(*b"edts")? {
        let mut edits = edits.at(&[*b"elst"])?;
        let (version, _) = edits.version()?;
        if edits.u32()? > 1 && version == 1 {
            let (lasts, from) = (edits.u64()?, edits.u64()?);
            track.late = if from == u64::MAX { lasts } else { 0 };
        }
    }
    let mdia = entry.at(&[*b"mdia"])?;
    let mut mdhd = mdia.at(&[*b"mdhd"])?;
    let (version, _) = mdhd.version()?;
    mdhd.take(if version == 1 { 16 } else { 8 })?;
    track.clock = mdhd.u32()?.max(1);
    let table = mdia.at(&[*b"minf", *b"stbl"])?;
    let mut stsd = table.at(&[*b"stsd"])?;
    stsd.take(8)?;
    while let Some((name, kind)) = stsd.next_box()? {
        match &name {
            b"avc1" | b"mp4v" => track.kinds.push(read_picture_kind(name, kind)?),
            b"mp4a" => track.sound = read_sound_kind(kind)?,
            _ => return Err(Error::NotAFilm("it is packed in a way that we do not know")),
        }
    }
    track.entries = read_table(table)?;
    Ok(track)
}

fn read_picture_kind(name: [u8; 4], mut entry: Slice<'_>) -> Result<Kind, Error> {
    entry.take(24)?;
    let (width, height) = (entry.u16()?, entry.u16()?);
    entry.take(50)?;
    if &name == b"mp4v" {
        return Ok(Kind { packing: Packing::Jpeg, width, height, parameters: Vec::new() });
    }
    let parameters = h264::parameters_in_annex_b(entry.at(&[*b"avcC"])?.0)
        .ok_or(Error::NotAFilm("its description of the pictures is damaged"))?;
    Ok(Kind { packing: Packing::H264, width, height, parameters })
}

fn read_sound_kind(mut entry: Slice<'_>) -> Result<Option<SoundKind>, Error> {
    entry.take(28)?;
    let mut esds = entry.at(&[*b"esds"])?;
    // Version and flags, then the descriptors as we write them: each with a length of one byte.
    esds.take(4 + 2 + 3 + 2 + 13)?;
    let (kind, length) = (esds.u8()?, esds.u8()?);
    Ok(if kind == 5 { SoundKind::from_config(esds.take(usize::from(length))?) } else { None })
}

/// Reads `count` rows, but believes in no more of them than there can be.
fn rows<const N: usize>(
    table: Option<Slice<'_>>,
    before: usize,
) -> Result<impl Iterator<Item = [u32; N]>, Error> {
    let mut table = table.unwrap_or(Slice(&[]));
    if !table.0.is_empty() {
        table.take(4 + before)?;
        table.u32()?;
    }
    Ok(table.0.chunks_exact(4 * N).map(|row| {
        std::array::from_fn(|at| {
            u32::from_be_bytes([row[4 * at], row[4 * at + 1], row[4 * at + 2], row[4 * at + 3]])
        })
    }))
}

fn read_table(table: Slice<'_>) -> Result<Vec<Entry>, Error> {
    let sizes: Vec<u32> = rows::<1>(table.find(*b"stsz")?, 4)?.map(|[size]| size).collect();
    let mut entries: Vec<Entry> =
        sizes.iter().map(|size| Entry { size: *size, ..Entry::default() }).collect();

    let durations = rows::<2>(table.find(*b"stts")?, 0)?;
    let mut lasts = durations.flat_map(|[count, lasts]| (0..count).map(move |_| u64::from(lasts)));
    let mut at = 0;
    for entry in &mut entries {
        entry.at = at;
        entry.lasts = lasts.next().unwrap_or_default();
        at += entry.lasts;
    }

    match table.find(*b"stss")? {
        Some(keys) => {
            for [number] in rows::<1>(Some(keys), 0)? {
                if let Some(entry) = (number as usize).checked_sub(1).and_then(|index| entries.get_mut(index))
                {
                    entry.key = true;
                }
            }
        }
        None => entries.iter_mut().for_each(|entry| entry.key = true),
    }

    let places: Vec<u64> = match table.find(*b"co64")? {
        Some(large) => {
            rows::<2>(Some(large), 0)?.map(|[high, low]| u64::from(high) << 32 | u64::from(low)).collect()
        }
        None => rows::<1>(table.find(*b"stco")?, 0)?.map(|[place]| u64::from(place)).collect(),
    };
    let runs: Vec<[u32; 3]> = rows::<3>(table.find(*b"stsc")?, 0)?.collect();
    let mut rest = entries.iter_mut();
    for (index, place) in places.iter().enumerate() {
        let run = runs.iter().rev().find(|[first, ..]| *first as usize <= index + 1);
        let [_, count, kind] = run.ok_or(Error::NotAFilm("its table of contents is damaged"))?;
        let mut offset = *place;
        for entry in rest.by_ref().take(*count as usize) {
            entry.offset = offset;
            entry.kind = (*kind as usize).saturating_sub(1);
            offset += u64::from(entry.size);
        }
    }
    Ok(entries)
}

/// Adds the samples of one piece. `start` is where its description begins.
fn read_piece(moof: &[u8], start: u64, tracks: &mut [Track]) -> Result<(), Error> {
    let mut rest = Slice(moof);
    while let Some((name, traf)) = rest.next_box()? {
        if &name != b"traf" {
            continue;
        }
        let mut tfhd = traf.at(&[*b"tfhd"])?;
        tfhd.version()?;
        let (id, kind) = (tfhd.u32()?, tfhd.u32()?);
        let mut tfdt = traf.at(&[*b"tfdt"])?;
        tfdt.version()?;
        let mut at = tfdt.u64()?;
        let mut trun = traf.at(&[*b"trun"])?;
        trun.take(8)?;
        let mut offset = start + u64::from(trun.u32()?);
        let Some(track) = tracks.iter_mut().find(|track| track.id == id) else { continue };
        while let (Ok(lasts), Ok(size), Ok(flags)) = (trun.u32(), trun.u32(), trun.u32()) {
            track.entries.push(Entry {
                at,
                lasts: u64::from(lasts),
                offset,
                size,
                key: flags & 0x1_0000 == 0,
                kind: (kind as usize).saturating_sub(1),
            });
            at += u64::from(lasts);
            offset += u64::from(size);
        }
    }
    Ok(())
}
