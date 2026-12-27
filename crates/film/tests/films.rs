//! Makes films and reads them back, with frames that only look like H.264.
#![allow(missing_docs, clippy::unwrap_used)]

use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use tactotum_film::{Error, Film, Frame, Packing, Writer};

const UPRIGHT: (u16, u16) = (720, 1520);
const TURNED: (u16, u16) = (1520, 720);
const AAC: [u8; 2] = [0x11, 0x90];

struct Place(PathBuf);

impl Place {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("tactotum-film-{}-{name}.mp4", std::process::id()));
        Self(path)
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn millis(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

/// A frame with a number in it. Its parameter sets tell the size apart.
fn bytes(number: u8, key: bool, size: (u16, u16)) -> Vec<u8> {
    let mut bytes = Vec::new();
    if key {
        bytes.extend([
            0,
            0,
            0,
            1,
            0x67,
            66,
            0,
            31,
            (size.0 >> 8) as u8 | 1,
            0,
            0,
            0,
            1,
            0x68,
            0xce,
            0x3c,
            0x80,
        ]);
    }
    bytes.extend([0, 0, 0, 1, if key { 0x65 } else { 0x41 }, number, 0x80]);
    bytes
}

fn add(writer: &mut Writer, at: u64, number: u8, key: bool, size: (u16, u16)) {
    let bytes = bytes(number, key, size);
    let packing = Packing::H264;
    let frame = Frame { at: millis(at), packing, key, width: size.0, height: size.1, bytes: &bytes };
    writer.frame(&frame).unwrap();
}

/// Three seconds, turned after the second one, with sound that begins a little later.
fn make(path: &Path) -> Writer {
    let mut writer = Writer::new(path);
    add(&mut writer, 0, 99, false, UPRIGHT); // Cannot be shown, because nothing is before it.
    writer.sound_is(&AAC);
    for number in 0..30_u8 {
        let at = u64::from(number) * 100;
        let size = if number < 20 { UPRIGHT } else { TURNED };
        add(&mut writer, at, number, number.is_multiple_of(10), size);
        writer.sound(millis(at + 50), &[number; 20]);
        writer.time_is(millis(at + 60)).unwrap();
    }
    writer
}

fn check(film: &Film, frames: usize) {
    for (index, sample) in film.samples().iter().enumerate().take(frames) {
        let number = index as u8;
        let size = if number < 20 { UPRIGHT } else { TURNED };
        assert_eq!((sample.at, sample.key), (millis(u64::from(number) * 100), number.is_multiple_of(10)));
        assert_eq!((sample.width, sample.height), size);
        assert_eq!(film.read(index).unwrap(), bytes(number, sample.key, size), "frame {index}");
    }
}

#[test]
fn a_finished_film_gives_back_what_was_put_in() {
    let place = Place::new("whole");
    let summary = make(&place.0).finish(millis(5000)).unwrap();
    assert_eq!((summary.length, summary.frames), (millis(5000), 30));
    assert_eq!(summary.bytes, fs::metadata(&place.0).unwrap().len());

    let film = Film::open(&place.0).unwrap();
    assert_eq!((film.samples().len(), film.length()), (30, millis(5000)));
    check(&film, 30);
    assert_eq!(film.samples()[29].lasts, millis(2100), "the last frame stands until the end");

    let sound = film.sound().unwrap();
    assert_eq!((sound.rate, sound.channels, sound.config.as_slice()), (48_000, 2, AAC.as_slice()));
    assert_eq!((sound.starts.len(), sound.starts[0]), (30, millis(50)));
    assert_eq!(film.read_sound(7).unwrap(), [7; 20]);
}

#[test]
fn jumping_finds_the_frame_and_where_to_begin() {
    let place = Place::new("jump");
    make(&place.0).finish(millis(5000)).unwrap();
    let film = Film::open(&place.0).unwrap();
    assert_eq!(film.shown_at(millis(0)), 0);
    assert_eq!(film.shown_at(millis(1449)), 14);
    assert_eq!(film.shown_at(millis(99_000)), 29);
    assert_eq!(film.begin_for(14), 10);
    assert_eq!(film.begin_for(20), 20);
    assert_eq!(film.begin_for(usize::MAX), 20);
    assert!(matches!(film.read(30), Err(Error::NoSuchFrame(30))));
}

#[test]
fn a_film_survives_a_power_cut_at_any_moment() {
    let place = Place::new("cut");
    drop(make(&place.0)); // Never finished.
    let whole = fs::read(&place.0).unwrap();
    let film = Film::open(&place.0).unwrap();
    let written = film.samples().len();
    assert!(written >= 20, "no more than a second is lost: {written}");
    check(&film, written);

    let mut most = 0;
    for length in (8192..whole.len()).step_by(37) {
        fs::write(&place.0, &whole[..length]).unwrap();
        match Film::open(&place.0) {
            Ok(film) => {
                check(&film, film.samples().len());
                assert!(film.samples().len() >= most, "more of the file is never less of the film");
                most = film.samples().len();
            }
            Err(Error::Empty) => assert_eq!(most, 0),
            Err(error) => panic!("cut at {length}: {error}"),
        }
    }
    assert!(most > 0);
}

#[test]
fn a_still_screen_is_kept_although_nothing_follows() {
    let place = Place::new("still");
    let mut writer = Writer::new(&place.0);
    add(&mut writer, 0, 1, true, UPRIGHT);
    writer.time_is(millis(500)).unwrap();
    writer.time_is(millis(1500)).unwrap();
    assert_eq!(Film::open(&place.0).unwrap().samples().len(), 1, "it is on the disk before the next frame");
    add(&mut writer, 600_000, 2, false, UPRIGHT);
    writer.finish(millis(600_500)).unwrap();
    let film = Film::open(&place.0).unwrap();
    assert_eq!(film.samples()[0].lasts, millis(600_000));
    assert_eq!((film.samples()[1].at, film.length()), (millis(600_000), millis(600_500)));
}

#[test]
fn pictures_of_a_phone_that_cannot_make_video_become_a_film_too() {
    let place = Place::new("jpeg");
    let mut writer = Writer::new(&place.0);
    for number in 0..3_u8 {
        let frame = Frame {
            at: millis(u64::from(number) * 250),
            packing: Packing::Jpeg,
            key: true,
            width: 360,
            height: 760,
            bytes: &[0xff, 0xd8, number],
        };
        writer.frame(&frame).unwrap();
    }
    writer.finish(millis(1000)).unwrap();
    let film = Film::open(&place.0).unwrap();
    assert_eq!(film.samples()[2].packing, Packing::Jpeg);
    assert_eq!(film.read(2).unwrap(), [0xff, 0xd8, 2]);
}

#[test]
fn without_frames_there_is_no_film_and_no_file() {
    let place = Place::new("empty");
    assert!(matches!(Writer::new(&place.0).finish(millis(1000)), Err(Error::Empty)));
    assert!(!place.0.exists());
}

#[test]
fn damaged_files_are_refused_or_read_but_never_fatal() {
    let place = Place::new("damaged");
    make(&place.0).finish(millis(5000)).unwrap();
    let whole = fs::read(&place.0).unwrap();
    let table = whole.windows(4).rposition(|name| name == b"moov").unwrap();
    for at in (0..64).chain(table - 4..whole.len()) {
        for value in [0, 1, 0x7f, 0xff] {
            let mut damaged = whole.clone();
            damaged[at] = value;
            fs::write(&place.0, &damaged).unwrap();
            if let Ok(film) = Film::open(&place.0) {
                for frame in 0..film.samples().len().min(40) {
                    let _ = film.read(frame);
                }
            }
        }
    }
}
