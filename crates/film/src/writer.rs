//! Making a film.

use std::{
    fs::File,
    io,
    os::unix::fs::FileExt as _,
    path::{Path, PathBuf},
    time::Duration,
};

use crate::{
    Error, Frame, PICTURE_CLOCK, Packing,
    boxes::Builder,
    describe::{
        FILM_CLOCK, Kinds, PICTURES, PictureKind, SOUND, SOUND_FRAME, SoundKind, Track, file_type, film_head,
    },
    from_ticks, h264, to_ticks,
};

/// Room for the head at the beginning of the file. It grows when the phone is turned for the first time.
const HEAD: u64 = 8192;

/// So much may be lost if the power goes.
const PIECE: Duration = Duration::from_secs(1);

/// The disk is asked to really write no more often than this.
const SYNC: Duration = Duration::from_secs(3);

/// Sound that comes a little too early or too late still follows on what was before.
const SOUND_SLACK: u64 = 2 * SOUND_FRAME as u64;

/// Where a sample is in the file, and when it is shown.
#[derive(Debug, Clone, Copy)]
struct Entry {
    at: u64,
    lasts: u64,
    offset: u64,
    size: u32,
    key: bool,
    /// Which description belongs to it, counted from 1.
    kind: u32,
    /// The first one of a piece.
    first: bool,
}

/// A sample that is not in the file yet.
#[derive(Debug)]
struct Waiting {
    entry: Entry,
    bytes: Vec<u8>,
}

/// What has become of a film.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    /// How long it is.
    pub length: Duration,
    /// How large the file is.
    pub bytes: u64,
    /// How many frames it has.
    pub frames: usize,
}

/// Makes a film. Does its work on the thread that calls it.
#[derive(Debug)]
pub struct Writer {
    path: PathBuf,
    /// There is a file as soon as there is a frame.
    file: Option<File>,
    end: u64,
    head_is_old: bool,
    pieces: u32,
    synced: Duration,
    kinds: Vec<PictureKind>,
    /// The frame that is shown now. How long, only the next one will tell.
    shown: Option<Waiting>,
    pictures: Vec<Entry>,
    new_pictures: Vec<Waiting>,
    sound: Option<SoundKind>,
    sounds: Vec<Entry>,
    new_sounds: Vec<Waiting>,
}

impl Writer {
    /// A film at a path. The file comes into being with the first frame.
    pub fn new(path: &Path) -> Self {
        Self {
            path: path.to_owned(),
            file: None,
            end: HEAD,
            head_is_old: true,
            pieces: 0,
            synced: Duration::ZERO,
            kinds: Vec::new(),
            shown: None,
            pictures: Vec::new(),
            new_pictures: Vec::new(),
            sound: None,
            sounds: Vec::new(),
            new_sounds: Vec::new(),
        }
    }

    /// Adds a frame. Everything before the first one that can be shown alone is left out.
    pub fn frame(&mut self, frame: &Frame<'_>) -> Result<(), Error> {
        let (parameters, bytes) = match frame.packing {
            Packing::H264 => {
                let parts = h264::take_apart(frame.bytes);
                (parts.parameters, parts.frame)
            }
            Packing::Jpeg => (Some(Vec::new()), frame.bytes.to_vec()),
        };
        if bytes.is_empty() {
            return Ok(());
        }
        let key = frame.key || frame.packing == Packing::Jpeg;
        let kind = match parameters.filter(|_| key) {
            Some(parameters) => self.kind(PictureKind {
                packing: frame.packing,
                width: frame.width,
                height: frame.height,
                parameters,
            }),
            None => match self.last_kind() {
                Some(kind) => kind,
                None => return Ok(()),
            },
        };
        let mut at = to_ticks(frame.at, PICTURE_CLOCK);
        if let Some(mut shown) = self.shown.take() {
            at = at.max(shown.entry.at + 1);
            shown.entry.lasts = at - shown.entry.at;
            self.new_pictures.push(shown);
        } else if let Some(last) = self.pictures.last() {
            at = at.max(last.at + 1);
        }
        let turned = self.new_pictures.last().is_some_and(|last| last.entry.kind != kind);
        if key || turned || self.is_due(frame.at) {
            self.write_piece(frame.at)?;
        }
        let entry = Entry { at, lasts: 0, offset: 0, size: bytes.len() as u32, key, kind, first: false };
        self.shown = Some(Waiting { entry, bytes });
        Ok(())
    }

    fn last_kind(&self) -> Option<u32> {
        let last = self.shown.as_ref().or(self.new_pictures.last()).map(|waiting| waiting.entry.kind);
        last.or_else(|| self.pictures.last().map(|entry| entry.kind))
    }

    fn kind(&mut self, kind: PictureKind) -> u32 {
        let known = self.kinds.iter().position(|known| *known == kind).unwrap_or_else(|| {
            self.kinds.push(kind);
            self.head_is_old = true;
            self.kinds.len() - 1
        });
        known as u32 + 1
    }

    fn is_due(&self, now: Duration) -> bool {
        let first = self.new_pictures.first().map(|first| from_ticks(first.entry.at, PICTURE_CLOCK));
        first.is_some_and(|first| now.saturating_sub(first) >= PIECE)
    }

    /// Says how the sound is packed. Without it, sound is left out.
    pub fn sound_is(&mut self, config: &[u8]) {
        if self.sound.is_none() {
            self.sound = SoundKind::from_config(config);
            self.head_is_old = true;
        }
    }

    /// Adds a piece of sound.
    pub fn sound(&mut self, at: Duration, bytes: &[u8]) {
        let Some(kind) = &self.sound else { return };
        let mut ticks = to_ticks(at, kind.rate);
        let last = self.new_sounds.last().map(|last| last.entry).or(self.sounds.last().copied());
        if let Some(last) = last {
            let next = last.at + u64::from(SOUND_FRAME);
            if ticks < next + SOUND_SLACK {
                ticks = next; // The clock of the phone trembles, the sound does not.
            }
        }
        let entry = Entry {
            at: ticks,
            lasts: u64::from(SOUND_FRAME),
            offset: 0,
            size: bytes.len() as u32,
            key: true,
            kind: 1,
            first: false,
        };
        self.new_sounds.push(Waiting { entry, bytes: bytes.to_vec() });
    }

    /// Tells how late it is when nothing else has been said for a while. What is still waiting goes to the disk.
    pub fn time_is(&mut self, now: Duration) -> Result<(), Error> {
        let since = self.shown.as_ref().map(|shown| from_ticks(shown.entry.at, PICTURE_CLOCK));
        if since.is_some_and(|since| now.saturating_sub(since) >= PIECE) {
            self.stop_showing(now);
        }
        if self.is_due(now) || self.new_sounds.len() > 100 { self.write_piece(now) } else { Ok(()) }
    }

    fn stop_showing(&mut self, now: Duration) {
        if let Some(mut shown) = self.shown.take() {
            shown.entry.lasts = to_ticks(now, PICTURE_CLOCK).saturating_sub(shown.entry.at).max(1);
            self.new_pictures.push(shown);
        }
    }

    /// Adds what is waiting to the file, as a piece that can be played with the head and nothing else.
    fn write_piece(&mut self, now: Duration) -> Result<(), Error> {
        if self.new_pictures.is_empty() && (self.new_sounds.is_empty() || self.file.is_none()) {
            return Ok(());
        }
        if self.head_is_old {
            self.write_head()?;
        }
        let Some(file) = &self.file else { return Ok(()) };
        self.pieces += 1;
        let place = |new: &mut Vec<Waiting>, offset: &mut u64| {
            for (index, waiting) in new.iter_mut().enumerate() {
                waiting.entry.first = index == 0;
                waiting.entry.offset = *offset;
                *offset += u64::from(waiting.entry.size);
            }
        };
        // How long the description is does not depend on what is in it, so it is written twice.
        let length = describe_piece(self.pieces, self.end, &self.new_pictures, &self.new_sounds).len() as u64;
        let mut offset = self.end + length + 8;
        place(&mut self.new_pictures, &mut offset);
        place(&mut self.new_sounds, &mut offset);
        let mut piece = describe_piece(self.pieces, self.end, &self.new_pictures, &self.new_sounds);
        let data = offset - self.end - length;
        piece.extend((data as u32).to_be_bytes());
        piece.extend(b"mdat");
        for waiting in self.new_pictures.iter().chain(&self.new_sounds) {
            piece.extend(&waiting.bytes);
        }
        file.write_all_at(&piece, self.end)?;
        self.end += piece.len() as u64;
        self.pictures.extend(self.new_pictures.drain(..).map(|waiting| waiting.entry));
        self.sounds.extend(self.new_sounds.drain(..).map(|waiting| waiting.entry));
        if now.saturating_sub(self.synced) >= SYNC || self.pieces == 1 {
            file.sync_data()?;
            self.synced = now;
        }
        Ok(())
    }

    fn write_head(&mut self) -> Result<(), Error> {
        let mut head = Builder::default();
        file_type(&mut head);
        head.put(*b"moov", |moov| {
            film_head(moov, 0);
            let pictures = Track { kinds: Kinds::Pictures(&self.kinds), millis: 0, ticks: 0, late: 0 };
            pictures.write(moov, |table| write_table(table, &[]));
            if let Some(kind) = &self.sound {
                Track { kinds: Kinds::Sound(kind), millis: 0, ticks: 0, late: 0 }
                    .write(moov, |table| write_table(table, &[]));
            }
            moov.put(*b"mvex", |mvex| {
                for track in [PICTURES, SOUND].iter().take(1 + usize::from(self.sound.is_some())) {
                    mvex.put_full(*b"trex", 0, 0, |trex| {
                        trex.u32(*track).u32(1).zeros(12);
                    });
                }
            });
        });
        let room = (HEAD as usize)
            .checked_sub(head.bytes.len() + 8)
            .ok_or_else(|| io::Error::other("the phone has changed the size of its picture too often"))?;
        head.put(*b"free", |free| {
            free.zeros(room);
        });
        let file = match &self.file {
            Some(file) => file,
            None => self.file.insert(File::create(&self.path)?),
        };
        file.write_all_at(&head.bytes, 0)?;
        self.head_is_old = false;
        Ok(())
    }

    /// Ends the film at a time and puts the table of contents in place. If this fails, the pieces are still there.
    pub fn finish(mut self, now: Duration) -> Result<Summary, Error> {
        self.stop_showing(now);
        self.write_piece(now)?;
        let Some(file) = &self.file else { return Err(Error::Empty) };
        let last = self.pictures.last().ok_or(Error::Empty)?;
        let ticks = to_ticks(now, PICTURE_CLOCK).max(last.at + last.lasts);
        close_gaps(&mut self.pictures, ticks);
        let length = from_ticks(ticks, PICTURE_CLOCK);

        let mut contents = Builder::default();
        contents.put(*b"moov", |moov| {
            let millis = length.as_millis() as u64;
            film_head(moov, millis);
            Track { kinds: Kinds::Pictures(&self.kinds), millis, ticks, late: 0 }
                .write(moov, |table| write_table(table, &self.pictures));
            if let (Some(kind), Some(first)) = (&self.sound, self.sounds.first()) {
                let (begins, last) = (first.at, self.sounds.last().unwrap_or(first));
                let ticks = last.at + last.lasts - begins;
                close_gaps(&mut self.sounds, begins + ticks);
                let late = begins * u64::from(FILM_CLOCK) / u64::from(kind.rate);
                let millis = late + ticks * u64::from(FILM_CLOCK) / u64::from(kind.rate);
                Track { kinds: Kinds::Sound(kind), millis, ticks, late }
                    .write(moov, |table| write_table(table, &self.sounds));
            }
        });
        file.write_all_at(&contents.bytes, self.end)?;
        file.sync_all()?; // Only when the new table is safe does the old head go.

        // The old head and all pieces become one block of data.
        let mut start = Builder::default();
        file_type(&mut start);
        let begin = start.bytes.len() as u64;
        start.u32(1).raw(b"mdat").u64(self.end - begin);
        file.write_all_at(&start.bytes, 0)?;
        file.sync_all()?;
        Ok(Summary { length, bytes: self.end + contents.bytes.len() as u64, frames: self.pictures.len() })
    }
}

/// Every sample lasts until the next one.
fn close_gaps(entries: &mut [Entry], end: u64) {
    let mut next = end;
    for entry in entries.iter_mut().rev() {
        entry.lasts = next.saturating_sub(entry.at);
        next = entry.at;
    }
}

/// `moof`: what the piece contains and when it is shown.
fn describe_piece(number: u32, start: u64, pictures: &[Waiting], sounds: &[Waiting]) -> Vec<u8> {
    let mut out = Builder::default();
    out.put(*b"moof", |moof| {
        moof.put_full(*b"mfhd", 0, 0, |mfhd| {
            mfhd.u32(number);
        });
        for (track, samples) in [(PICTURES, pictures), (SOUND, sounds)] {
            let Some(first) = samples.first() else { continue };
            moof.put(*b"traf", |traf| {
                // Places count from this box; the description belongs to all samples.
                traf.put_full(*b"tfhd", 0, 0x02_0002, |tfhd| {
                    tfhd.u32(track).u32(first.entry.kind);
                });
                traf.put_full(*b"tfdt", 1, 0, |tfdt| {
                    tfdt.u64(first.entry.at);
                });
                traf.put_full(*b"trun", 0, 0x701, |trun| {
                    trun.u32(samples.len() as u32).u32(first.entry.offset.saturating_sub(start) as u32);
                    for sample in samples {
                        // "Depends on nothing", or "depends on others and is no place to begin".
                        let flags = if sample.entry.key { 0x0200_0000 } else { 0x0101_0000 };
                        trun.u32(sample.entry.lasts as u32).u32(sample.entry.size).u32(flags);
                    }
                });
            });
        }
    });
    out.bytes
}

/// The table of contents of a track.
fn write_table(out: &mut Builder, entries: &[Entry]) {
    let mut durations: Vec<(u32, u32)> = Vec::new();
    for entry in entries {
        let lasts = u32::try_from(entry.lasts).unwrap_or(u32::MAX);
        match durations.last_mut() {
            Some((count, same)) if *same == lasts => *count += 1,
            _ => durations.push((1, lasts)),
        }
    }
    out.put_full(*b"stts", 0, 0, |stts| {
        stts.u32(durations.len() as u32);
        for (count, lasts) in &durations {
            stts.u32(*count).u32(*lasts);
        }
    });
    if entries.iter().any(|entry| !entry.key) {
        let keys = entries.iter().enumerate().filter(|(_, entry)| entry.key);
        out.put_full(*b"stss", 0, 0, |stss| {
            stss.u32(keys.clone().count() as u32);
            for (index, _) in keys {
                stss.u32(index as u32 + 1);
            }
        });
    }
    // A piece of the film is a "chunk" here: samples that follow each other in the file.
    let mut chunks: Vec<(u64, u32, u32)> = Vec::new();
    for entry in entries {
        match chunks.last_mut() {
            Some((_, count, _)) if !entry.first => *count += 1,
            _ => chunks.push((entry.offset, 1, entry.kind)),
        }
    }
    let mut runs: Vec<(u32, u32, u32)> = Vec::new();
    for (index, (_, count, kind)) in chunks.iter().enumerate() {
        if runs.last().is_none_or(|last| (last.1, last.2) != (*count, *kind)) {
            runs.push((index as u32 + 1, *count, *kind));
        }
    }
    out.put_full(*b"stsc", 0, 0, |stsc| {
        stsc.u32(runs.len() as u32);
        for (first, count, kind) in &runs {
            stsc.u32(*first).u32(*count).u32(*kind);
        }
    });
    out.put_full(*b"stsz", 0, 0, |stsz| {
        stsz.u32(0).u32(entries.len() as u32);
        for entry in entries {
            stsz.u32(entry.size);
        }
    });
    let is_large = chunks.last().is_some_and(|(offset, _, _)| *offset > u64::from(u32::MAX));
    out.put_full(if is_large { *b"co64" } else { *b"stco" }, 0, 0, |places| {
        places.u32(chunks.len() as u32);
        for (offset, _, _) in &chunks {
            if is_large {
                places.u64(*offset);
            } else {
                places.u32(*offset as u32);
            }
        }
    });
}
