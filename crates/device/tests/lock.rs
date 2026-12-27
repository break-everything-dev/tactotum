//! Locks and unlocks a real Android with every kind of code. See `phone.rs`.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used, clippy::print_stdout, dead_code)]

mod playground;

use std::{process::Command, time::Instant};

use playground::Playground;
use tactotum_core::ports::Phone as _;
use tactotum_device::{Code, CodeKind, Locked};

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
    // The camera is started first and sees nothing of the unlocking.
    let path = std::env::temp_dir().join("tactotum-film-after-unlocking.mp4");
    let film = phone.session.film(&path, false);
    let begun = Instant::now();
    unlock(&phone, &Code::pin("1234").unwrap()).await;
    let (unlocked, filmed) = (begun.elapsed(), film.position());
    println!("after {unlocked:?}, the film is {filmed:?} long");
    assert!(filmed < unlocked / 2);
    film.finish().await.unwrap();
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
