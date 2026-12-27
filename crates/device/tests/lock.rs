//! Locks and unlocks a real Android with every kind of code. See `phone.rs`.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used, clippy::print_stdout, dead_code)]

mod playground;

use std::{
    process::Command,
    time::{Duration, Instant},
};

use playground::Playground;
use tactotum_core::ports::Phone as _;
use tactotum_device::{Code, CodeKind, Locked, Work};
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    time::{sleep, timeout},
};

/// Takes the code away again, even if the test has failed. Otherwise nobody could use the phone any more.
struct Cleared {
    serial: String,
    code: &'static str,
}

impl Drop for Cleared {
    fn drop(&mut self) {
        // The place where the code is entered stays open on some versions, until the screen has been off.
        let clear = format!(
            "locksettings clear --old {}; input keyevent KEYCODE_SLEEP; sleep 1; input keyevent KEYCODE_WAKEUP; \
             sleep 1; wm dismiss-keyguard",
            self.code
        );
        let _ = Command::new("adb").args(["-s", &self.serial, "shell", &clear]).status();
    }
}

async fn set(phone: &Playground, kind: &str, code: &'static str) -> Cleared {
    let answer = phone.shell(&format!("locksettings set-{kind} {code}")).await;
    println!("{answer}");
    Cleared { serial: phone.adb.serial().into(), code }
}

async fn lock(phone: &Playground) {
    phone.session.lock().await.unwrap();
    let presence = phone.session.presence().await.unwrap();
    assert!(presence.locked && !presence.awake, "{presence:?}");
}

async fn unlock(phone: &Playground, code: &Code) {
    let begun = Instant::now();
    phone.session.unlock(Some(code)).await.unwrap();
    println!("unlocked with {code:?} in {:?}", begun.elapsed());
    let presence = phone.session.presence().await.unwrap();
    assert!(!presence.locked && presence.awake, "{presence:?}");
}

#[tokio::test]
#[ignore = "needs a phone"]
async fn a_phone_without_a_code_just_wakes_up() {
    let phone = Playground::at("list").await;
    phone.session.lock().await.unwrap();
    assert!(!phone.session.presence().await.unwrap().awake);
    phone.session.unlock(None).await.unwrap();
    let presence = phone.session.presence().await.unwrap();
    assert!(presence.awake && !presence.locked);
    phone.until("what was there before", |screen| screen.package == playground::APP).await;
}

#[tokio::test]
#[ignore = "needs a phone"]
async fn a_pin_is_tried_once_and_the_right_one_opens() {
    let phone = Playground::at("list").await;
    let _cleared = set(&phone, "pin", "1234").await;
    lock(&phone).await;
    assert_eq!(phone.session.unlock(None).await, Err(Locked::NoCode { wanted: Some(CodeKind::Pin) }));
    let other = Err(Locked::OtherKind { wanted: CodeKind::Pin, known: CodeKind::Pattern });
    assert_eq!(phone.session.unlock(Some(&Code::pattern("1478").unwrap())).await, other);
    assert_eq!(phone.session.unlock(Some(&Code::pin("9876").unwrap())).await, Err(Locked::WrongCode));
    // The camera gets ready meanwhile and sees nothing of the unlocking.
    let camera = phone.session.camera();
    unlock(&phone, &Code::pin("1234").unwrap()).await;
    let path = std::env::temp_dir().join("tactotum-film-after-unlocking.mp4");
    let (begun, film) = (Instant::now(), camera.film(&path, false));
    while film.position().is_zero() && begun.elapsed().as_secs() < 20 {
        sleep(Duration::from_millis(5)).await;
    }
    println!("the first picture came {:?} after the word", begun.elapsed());
    let filmed = film.finish().await.unwrap();
    assert!(filmed.length <= begun.elapsed(), "nothing from before: {filmed:?}");
    std::fs::remove_file(&path).unwrap();
    // It is open already.
    unlock(&phone, &Code::pin("1234").unwrap()).await;
}

/// From Android 14 on, a phone may look at a PIN of six digits by itself, without a key to confirm.
#[tokio::test]
#[ignore = "needs a phone"]
async fn a_pin_that_the_phone_confirms_by_itself_is_tried_once_as_well() {
    let phone = Playground::at("list").await;
    let _cleared = set(&phone, "pin", "271828").await;
    phone
        .shell("settings put secure lock_pin_auto_confirm 1; locksettings set-pin --old 271828 271828")
        .await;
    lock(&phone).await;
    assert_eq!(phone.session.unlock(Some(&Code::pin("314159").unwrap())).await, Err(Locked::WrongCode));
    unlock(&phone, &Code::pin("271828").unwrap()).await;
}

#[tokio::test]
#[ignore = "needs a phone"]
async fn a_password_opens() {
    let phone = Playground::at("list").await;
    let _cleared = set(&phone, "password", "Tea-4-two").await;
    lock(&phone).await;
    assert_eq!(
        phone.session.unlock(Some(&Code::password("tea-4-two").unwrap())).await,
        Err(Locked::WrongCode)
    );
    unlock(&phone, &Code::password("Tea-4-two").unwrap()).await;
}

#[tokio::test]
#[ignore = "needs a phone"]
async fn a_pattern_is_drawn() {
    let phone = Playground::at("list").await;
    let _cleared = set(&phone, "pattern", "14789").await;
    lock(&phone).await;
    assert_eq!(phone.session.unlock(Some(&Code::pattern("1236").unwrap())).await, Err(Locked::WrongCode));
    unlock(&phone, &Code::pattern("14789").unwrap()).await;
}

/// Ends ADB on the computer, and with it every connection to the phone. Then it comes back. (`adb reconnect device`
/// would be simpler, but after it ADB on Android 9 to 11 does not answer any more.)
async fn cut_the_connection(phone: &Playground) {
    for arguments in [&["kill-server"][..], &["start-server"], &["-s", phone.adb.serial(), "wait-for-device"]]
    {
        assert!(Command::new("adb").args(arguments).status().unwrap().success(), "{arguments:?}");
    }
    assert!(phone.adb.wait(Duration::from_secs(20)).await, "the phone did not come back");
}

/// The names of the helpers that run.
async fn helpers(phone: &Playground) -> String {
    phone.shell("grep -ao 'tactotum-[0-9a-f]*-[0-9a-f]*' /proc/net/unix | sort -u").await.trim().to_owned()
}

/// The computer has gone for good, and the helper notices. Nothing is asked of the helper, or it would stay.
async fn vanish(phone: Playground) -> Playground {
    cut_the_connection(&phone).await;
    let begun = Instant::now();
    assert!(!helpers(&phone).await.is_empty(), "the helper has not outlived the connection");
    while !helpers(&phone).await.is_empty() {
        assert!(begun.elapsed().as_secs() < 40, "the helper does not leave");
        sleep(Duration::from_millis(500)).await;
    }
    println!("the helper left {:?} after the phone had come back", begun.elapsed());
    drop(phone);
    Playground::at("").await
}

#[tokio::test]
#[ignore = "needs a phone"]
async fn what_we_have_opened_is_locked_if_the_computer_vanishes_but_not_after_a_hiccup() {
    let phone = Playground::at("list").await;
    let _cleared = set(&phone, "pin", "1234").await;
    lock(&phone).await;
    unlock(&phone, &Code::pin("1234").unwrap()).await;
    let working = phone.session.begin(Work::default()).await.unwrap();

    cut_the_connection(&phone).await;
    for _ in 0..2 {
        let presence = phone.session.presence().await.unwrap();
        assert!(presence.awake && !presence.locked, "locked in the middle of a run: {presence:?}");
        sleep(Duration::from_secs(22)).await; // Longer than the helper waits for somebody.
    }

    std::mem::forget(working); // Whoever vanishes does not give anything back.
    let phone = vanish(phone).await;
    let presence = phone.session.presence().await.unwrap();
    assert!(presence.locked && !presence.awake, "{presence:?}");
    unlock(&phone, &Code::pin("1234").unwrap()).await;
}

#[tokio::test]
#[ignore = "needs a phone"]
async fn a_phone_in_the_hands_of_its_owner_is_not_locked_when_the_computer_vanishes() {
    let phone = Playground::at("list").await;
    let _cleared = set(&phone, "pin", "1234").await;
    lock(&phone).await;
    unlock(&phone, &Code::pin("1234").unwrap()).await;
    let screen = phone.look().await;
    phone.finger_tap(playground::find(&screen, "status").1.bounds.centre()).await;
    let presence = vanish(phone).await.session.presence().await.unwrap();
    assert!(!presence.locked, "{presence:?}");
}

/// ADB does not notice for a long time that a laptop is out of reach of the Wi-Fi.
#[tokio::test]
#[ignore = "needs a phone"]
async fn a_computer_that_falls_silent_is_given_up_and_one_that_is_there_is_not() {
    let phone = Playground::at("list").await;
    let mut news = phone.session.news();
    let mut silent = phone.adb.socket(&helpers(&phone).await).await.unwrap();
    let hello = br#"{"id":1,"do":"hello"}"#;
    silent.write_all(&[0, 0, 0, hello.len() as u8, 0, 0, 0, 0]).await.unwrap();
    silent.write_all(hello).await.unwrap();
    let begun = Instant::now();
    let mut heard = Vec::new();
    timeout(Duration::from_secs(50), silent.read_to_end(&mut heard)).await.unwrap().unwrap();
    println!("given up after {:?}", begun.elapsed());
    assert!(!heard.is_empty() && begun.elapsed().as_secs() >= 29);
    while let Ok(news) = news.try_recv() {
        assert_ne!(news, tactotum_device::News::Lost, "the other one was given up too");
    }
}
