//! Measures how long the everyday things take, compared with the usual tools, and writes a table in Markdown.
//! Opens the settings of the phone and scrolls in them. Changes nothing.
//!
//! `cargo run -p tactotum-device --example measure`
#![allow(clippy::print_stdout)]

use std::{
    error::Error,
    future::Future,
    time::{Duration, Instant},
};

use tactotum_adb::{Device, Server};
use tactotum_core::{
    gesture::{Direction, Gesture},
    guard::Guard,
    ports::Phone as _,
    settings::Settings,
    task::Allowed,
};
use tactotum_device::{Phones, Work};
use tokio::io::AsyncReadExt as _;

/// The middle one of all times, and the one that nine out of ten stay below.
struct Times {
    middle: Duration,
    most: Duration,
}

async fn times<F: Future<Output = Result<(), Box<dyn Error>>>>(
    count: usize,
    mut what: impl FnMut() -> F,
) -> Result<Times, Box<dyn Error>> {
    let mut all = Vec::new();
    for _ in 0..count {
        let begun = Instant::now();
        what().await?;
        all.push(begun.elapsed());
    }
    all.sort();
    Ok(Times { middle: all[count / 2], most: all[count * 9 / 10] })
}

fn row(what: &str, times: &Times) {
    let millis = |time: Duration| time.as_secs_f64() * 1000.0;
    println!("| {what} | {:.0} ms | {:.0} ms |", millis(times.middle), millis(times.most));
}

/// Waits until no helper runs any more. It leaves 20 seconds after the last of us.
async fn gone(adb: &Device) -> Result<(), Box<dyn Error>> {
    while !adb.shell("grep -a tactotum- /proc/net/unix").await?.stdout.is_empty() {
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let phones = Phones::open().await?;
    let phone = phones.list().into_iter().find(|phone| phone.api > 0).ok_or("no phone")?;
    let adb = Server::open().await?.device(&phone.id.0);
    adb.shell("input keyevent KEYCODE_WAKEUP; wm dismiss-keyguard; am start -W -a android.settings.SETTINGS")
        .await?;

    gone(&adb).await?; // One that is still there from before would be found again, which takes no time at all.
    println!("| | half take less than | nine out of ten |\n|---|---|---|");
    let begun = Instant::now();
    let session = phones.session(&phone.id).await?;
    let opened = begun.elapsed();
    session.unlock(None).await?;
    let work = session.begin(Work { despite_fingers: true, ..Work::default() }).await?; // It must not fall asleep.
    adb.shell("am start -W -a android.settings.SETTINGS").await?;
    session.settle(Duration::from_millis(500), Duration::from_secs(10)).await?;
    let things = session.look().await?.nodes.len();

    let look = times(30, || async { Ok(session.look().await.map(drop)?) }).await?;
    row(&format!("look at the {things} things in the settings"), &look);
    let picture = times(10, || async { Ok(session.picture(1024).await.map(drop)?) }).await?;
    row("a picture, 1024 pixels high", &picture);
    let screencap = times(10, || async {
        adb.exec("screencap -p").await?.read_to_end(&mut Vec::new()).await?;
        Ok(())
    });
    row("the same with `screencap`", &screencap.await?);

    let guard = Guard::new(&[], &Settings::default());
    let mut direction = Direction::Down;
    let scroll = times(10, || {
        direction = if direction == Direction::Down { Direction::Up } else { Direction::Down };
        let (session, guard, gesture) = (&session, &guard, Gesture::Scroll { target: None, direction });
        async move {
            let screen = session.look().await?;
            let cleared = guard.clear(&screen, gesture, &Allowed::default())?;
            session.act(&cleared).await?;
            session.settle(Duration::from_millis(100), Duration::from_secs(5)).await?;
            session.look().await?;
            Ok(())
        }
    });
    row("look, scroll, wait for quiet (0.1 s), look again", &scroll.await?);
    let question = times(30, || async { Ok(session.presence().await.map(drop)?) }).await?;
    row("ask whether the phone is awake and in use", &question);
    let mut films = Vec::new();
    for _ in 0..3 {
        // An app starts meanwhile, as it does at the beginning of a task.
        let path = std::env::temp_dir().join("tactotum-measure.mp4");
        let begun = Instant::now();
        let film = session.film(&path, false);
        adb.shell("am force-stop com.android.settings; am start -a android.settings.SETTINGS").await?;
        while film.position().is_zero() && begun.elapsed() < Duration::from_secs(20) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        films.push(begun.elapsed());
        film.finish().await?;
        std::fs::remove_file(&path)?;
    }
    films.sort();
    row("the first picture of a film, while an app starts", &Times { middle: films[1], most: films[2] });
    println!("\nStarting the helper from nothing took {:.0} ms.", opened.as_secs_f64() * 1000.0);

    work.end().await;
    drop((session, phones));
    gone(&adb).await?; // `uiautomator` needs the place that the helper has.
    let dump = times(5, || async {
        let output = adb.shell("uiautomator dump /dev/null").await?;
        if output.code == 0 { Ok(()) } else { Err(output.text().into()) }
    });
    match dump.await {
        Ok(dump) => {
            println!("\n| for comparison | | |\n|---|---|---|");
            row("look with `uiautomator dump`", &dump);
        }
        Err(error) => println!("\n`uiautomator dump` failed: {error}"),
    }
    Ok(())
}
