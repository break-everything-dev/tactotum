//! Shows our films to somebody else's player.
#![allow(missing_docs, clippy::unwrap_used)]

use std::{fs, path::Path, process::Command, time::Duration};

use tactotum_film::{Film, Frame, Packing, Writer};

/// Real frames of H.264, one second at ten frames each second, with a key frame at the beginning and in the middle.
fn encode(folder: &Path, size: &str) -> Vec<(bool, Vec<u8>)> {
    let file = folder.join(format!("{size}.h264"));
    let status = Command::new("ffmpeg")
        .args(["-v", "error", "-y", "-f", "lavfi", "-i", &format!("testsrc=size={size}:rate=10:duration=1")])
        .args(["-c:v", "libx264", "-bf", "0", "-g", "5", "-pix_fmt", "yuv420p"])
        .args(["-bsf:v", "h264_metadata=aud=insert"])
        .arg(&file)
        .status()
        .unwrap();
    assert!(status.success());
    let bytes = fs::read(file).unwrap();
    let mark = b"\0\0\0\x01\x09";
    let mut starts: Vec<usize> =
        bytes.windows(5).enumerate().filter(|(_, at)| at == mark).map(|(at, _)| at).collect();
    starts.push(bytes.len());
    let frames = starts.windows(2).map(|ends| bytes[ends[0]..ends[1]].to_vec());
    frames.enumerate().map(|(index, frame)| (index % 5 == 0, frame)).collect()
}

/// How many frames a player can decode, and what it complains about.
fn play(film: &Path) -> (usize, String) {
    let output = Command::new("ffprobe")
        .args(["-v", "warning", "-select_streams", "v", "-count_frames"])
        .args(["-show_entries", "stream=nb_read_frames", "-of", "csv=p=0"])
        .arg(film)
        .output()
        .unwrap();
    let count = String::from_utf8_lossy(&output.stdout).trim().trim_end_matches(',').parse().unwrap_or(0);
    (count, String::from_utf8_lossy(&output.stderr).into_owned())
}

fn probe(film: &Path, what: &str) -> String {
    let output = Command::new("ffprobe")
        .args(["-v", "error", "-show_entries", what, "-of", "csv=p=0"])
        .arg(film)
        .output();
    String::from_utf8(output.unwrap().stdout).unwrap().trim().to_owned()
}

#[test]
#[ignore = "needs ffmpeg"]
fn others_can_play_our_films_finished_or_not_and_turned_in_the_middle() {
    let folder = std::env::temp_dir().join(format!("tactotum-players-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let frames: Vec<_> = [("360x640", (360, 640)), ("640x360", (640, 360)), ("360x640", (360, 640))]
        .into_iter()
        .flat_map(|(name, size)| {
            encode(&folder, name).into_iter().map(move |(key, frame)| (size, key, frame))
        })
        .collect();
    let path = folder.join("film.mp4");
    let mut writer = Writer::new(&path);
    let mut at = Duration::ZERO;
    for (index, ((width, height), key, bytes)) in frames.iter().enumerate() {
        let frame = Frame { at, packing: Packing::H264, key: *key, width: *width, height: *height, bytes };
        writer.frame(&frame).unwrap();
        at += Duration::from_millis(if index == 12 { 3000 } else { 100 }); // Nothing moves for a while.
    }
    at += Duration::from_secs(1);
    writer.time_is(at).unwrap();
    let (count, complaints) = play(&path);
    assert_eq!((count, complaints.as_str()), (30, ""), "in the middle of filming");

    writer.finish(at).unwrap();
    let (count, complaints) = play(&path);
    assert_eq!((count, complaints.as_str()), (30, ""), "finished");
    let length: f64 = probe(&path, "format=duration").parse().unwrap();
    assert!((length - 6.9).abs() < 0.01, "{length}");

    let jump = Command::new("ffmpeg")
        .args(["-v", "warning", "-ss", "4.5", "-i"])
        .arg(&path)
        .args(["-frames:v", "1", "-f", "null", "-"])
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&jump.stderr), "", "jumping into the turned part");

    let film = Film::open(&path).unwrap();
    assert_eq!((film.samples()[9].width, film.samples()[10].width), (360, 640));
    fs::remove_dir_all(&folder).unwrap();
}
