//! Films a real Android. See `phone.rs`.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used, clippy::print_stdout, dead_code)]

mod playground;

use std::{
    path::Path,
    process::Command,
    time::{Duration, Instant},
};

use playground::Playground;
use tactotum_device::{FrameKind, Work};
use tactotum_film::{Film, Packing};
use tokio::time::timeout;

const LONG: Duration = Duration::from_secs(60);

/// What somebody else's player finds wrong with a film. Nothing, if there is no such player here.
fn complaints(film: &Path) -> String {
    let play =
        Command::new("ffmpeg").args(["-v", "warning", "-i"]).arg(film).args(["-f", "null", "-"]).output();
    play.map_or_else(|_| String::new(), |output| String::from_utf8_lossy(&output.stderr).into_owned())
}

#[tokio::test]
#[ignore = "needs a phone"]
async fn a_film_shows_what_happened_even_if_the_phone_is_turned() {
    let phone = Playground::at("moving").await;
    let path = std::env::temp_dir().join("tactotum-film-of-a-phone.mp4");
    let begun = Instant::now();
    let film = phone.session.film(&path, true).await.unwrap();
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
