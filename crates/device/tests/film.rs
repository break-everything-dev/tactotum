//! Films a real Android. See `phone.rs`.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used, clippy::print_stdout, dead_code)]

mod playground;

use std::{
    path::Path,
    process::Command,
    time::{Duration, Instant},
};

use playground::Playground;
use tactotum_core::{
    gesture::{Gesture, Target},
    ports::Phone as _,
    screen::{Point, Size},
};
use tactotum_device::{Filming, FrameKind, Work};
use tactotum_film::{Film, Packing};
use tokio::time::timeout;

const LONG: Duration = Duration::from_secs(60);

async fn begins(film: &Filming) {
    let end = Instant::now() + LONG;
    while film.position().is_zero() {
        assert!(Instant::now() < end, "the film does not begin");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// What somebody else's player finds wrong with a film when it decodes all of it. Nothing, if there is no such player.
fn complaints(film: &Path) -> String {
    Command::new("ffprobe")
        .args(["-v", "warning", "-count_frames", "-show_entries", "stream=index"])
        .arg(film)
        .output()
        .map_or_else(|_| String::new(), |output| String::from_utf8_lossy(&output.stderr).into_owned())
}

#[tokio::test]
#[ignore = "needs a phone"]
async fn a_film_shows_what_happened_even_if_the_phone_is_turned() {
    let phone = Playground::at("moving").await;
    let path = std::env::temp_dir().join("tactotum-film-of-a-phone.mp4");
    let begun = Instant::now();
    let film = phone.session.film(&path, true);
    begins(&film).await;
    println!("the first frame came after {:?}", begun.elapsed());
    tokio::time::sleep(Duration::from_secs(2)).await;
    phone.shell("settings put system accelerometer_rotation 0; settings put system user_rotation 1").await;
    phone.until("the wide screen", |screen| screen.size.width > screen.size.height).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    phone.shell("settings put system user_rotation 0").await;
    phone.until("the upright screen", |screen| screen.size.width < screen.size.height).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    let position = film.position();
    let filmed = film.finish().await.unwrap();
    println!("{filmed:?}");
    assert!(filmed.length >= position && filmed.length < position + Duration::from_secs(5));

    let read = Film::open(&path).unwrap();
    let samples = read.samples();
    println!(
        "{} frames, sound: {:?}",
        samples.len(),
        read.sound().map(|sound| (sound.rate, sound.starts.len()))
    );
    assert_eq!(read.length(), filmed.length);
    assert!(samples.iter().any(|sample| sample.width > sample.height), "the turned phone is in it");
    assert!(samples.iter().any(|sample| sample.width < sample.height));
    if samples.iter().all(|sample| sample.packing == Packing::H264) {
        assert!(samples.iter().filter(|sample| sample.key).count() >= 3);
    }
    assert_eq!(complaints(&path), "");
    if std::env::var_os("KEEP_FILM").is_none() {
        std::fs::remove_file(&path).unwrap();
    }
}

/// The colour of a place in the last picture of a film, or `None` without `ffmpeg`.
fn last_colour(film: &Path, at: Point, screen: Size) -> Option<[u8; 3]> {
    // Everything is decoded, and each picture written over the one before.
    let scale = format!("scale={}:{}", screen.width, screen.height);
    let picture = film.with_extension("rgb");
    let status = Command::new("ffmpeg")
        .args(["-v", "error", "-y", "-i"])
        .arg(film)
        .args(["-vf", &scale, "-pix_fmt", "rgb24", "-update", "1", "-f", "image2", "-c:v", "rawvideo"])
        .arg(&picture)
        .status();
    if !status.ok()?.success() {
        return None;
    }
    let bytes = std::fs::read(&picture).unwrap();
    std::fs::remove_file(&picture).unwrap();
    let start = 3 * (at.y * screen.width + at.x) as usize;
    Some([bytes[start], bytes[start + 1], bytes[start + 2]])
}

#[tokio::test]
#[ignore = "needs a phone"]
async fn the_last_picture_shows_what_was_done_last() {
    let phone = Playground::at("canvas").await;
    let path = std::env::temp_dir().join("tactotum-film-with-an-end.mp4");
    let film = phone.session.film(&path, false);
    begins(&film).await;
    let screen = phone.look().await;
    let place = Point { x: screen.size.width / 2, y: screen.size.height / 3 };
    phone.act(&screen, Gesture::Tap(Target::Point(place))).await.unwrap();
    // As the pilot does it. The app has drawn then, but the picture may still be on its way.
    phone.session.settle(Duration::from_millis(100), LONG).await.unwrap();
    let begun = Instant::now();
    film.finish().await.unwrap();
    println!("the film took {:?} to end", begun.elapsed());
    // Where the finger was, there is a yellow dot on dark blue now.
    if let Some([red, green, blue]) = last_colour(&path, place, screen.size) {
        assert!(red > 180 && green > 140 && blue < 140, "{red} {green} {blue}");
    }
    std::fs::remove_file(&path).unwrap();
}

#[tokio::test]
#[ignore = "needs a phone"]
async fn several_people_watch_and_whoever_comes_late_sees_a_still_screen() {
    let phone = Playground::at("list").await;
    let mut first = phone.session.view(720).await.unwrap();
    let frame = timeout(LONG, first.next()).await.unwrap().unwrap();
    println!("{frame:?}");
    assert!(frame.key && frame.size.height <= 720);
    if frame.kind == FrameKind::H264 {
        assert_eq!(frame.bytes[..4], [0, 0, 0, 1]);
        assert_eq!(frame.bytes[4] & 0x1f, 7, "the parameter sets come first");
    }
    tokio::time::sleep(Duration::from_secs(3)).await; // Until nothing moves any more.
    let mut second = phone.session.view(720).await.unwrap();
    let frame = timeout(Duration::from_secs(2), second.next()).await.expect("what is there is shown at once");
    assert!(frame.unwrap().key);
}

#[tokio::test]
#[ignore = "needs a phone"]
async fn the_panel_can_stay_dark_while_we_work() {
    let phone = Playground::at("list").await;
    let work = phone.session.begin(Work { dark: true, ..Work::default() }).await.unwrap();
    let screen = phone.look().await;
    phone.tap(&screen, "Mark Row 1").await.unwrap();
    phone.says("Marked Row 1").await;
    work.end().await;
}
