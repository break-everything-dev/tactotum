//! What a session does when things go wrong, with a made-up phone.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

mod pretend;

use std::time::Duration;

use pretend::{
    Reaction::{Answer, Bytes, HangUp, Refuse, Tell},
    phone,
};
use tactotum_core::{
    gesture::{Gesture, Key},
    guard::{Cleared, Guard},
    phone::Link,
    ports::{Phone as _, PhoneError},
    screen::Screen,
    settings::Settings,
    task::Allowed,
};
use tactotum_device::{Code, CodeKind, FrameKind, Locked, News, Trouble, Work};
use tactotum_film::Film;
use tokio::time::timeout;

const SCREEN: &str =
    r#"{"generation":3,"look":8,"package":"com.example.player","windows":["com.example.player"]}"#;
const SOON: Duration = Duration::from_secs(5);

fn home() -> Cleared {
    let guard = Guard::new(&[], &Settings::default());
    guard.clear(&Screen::default(), Gesture::Press(Key::Home), &Allowed::default()).unwrap()
}

#[tokio::test]
async fn a_helper_is_brought_along_once_and_used_by_everybody() {
    let pretend = phone("SERIAL0001", &[], |_, _| Answer(SCREEN)).await;
    let session = pretend.phones.session(&pretend.id).await.unwrap();
    assert_eq!(session.look().await.unwrap().package, "com.example.player");
    let again = pretend.phones.session(&pretend.id).await.unwrap();
    again.look().await.unwrap();
    assert_eq!((pretend.pushed(), pretend.asked("hello").len()), (1, 1));
}

#[tokio::test]
async fn a_helper_of_another_version_is_sent_away_first() {
    let old = "tactotum-0000000000000000-00000000000000000000000000000001";
    let pretend = phone("SERIAL0001", &[old], |_, _| Answer(SCREEN)).await;
    pretend.phones.session(&pretend.id).await.unwrap();
    assert_eq!(pretend.asked("quit").len(), 1);
    let told = pretend.told.lock().unwrap();
    assert_eq!((told.pushed, told.running.len()), (1, 1));
    assert_ne!(told.running[0], old);
}

#[tokio::test]
async fn a_question_is_asked_again_when_the_cable_has_wobbled() {
    let react = |_: &str, before| if before == 0 { HangUp } else { Answer(SCREEN) };
    let pretend = phone("SERIAL0001", &[], react).await;
    let session = pretend.phones.session(&pretend.id).await.unwrap();
    let mut news = session.news();
    assert_eq!(session.look().await.unwrap().look, 8);
    assert_eq!(timeout(SOON, news.recv()).await.unwrap(), Ok(News::Lost));
    // It is the same helper: the phone has kept it.
    assert_eq!((pretend.pushed(), pretend.asked("hello").len()), (1, 2));
}

#[tokio::test]
async fn a_gesture_is_never_done_twice() {
    let pretend =
        phone("SERIAL0001", &[], |_, before| if before == 0 { HangUp } else { Answer("null") }).await;
    let session = pretend.phones.session(&pretend.id).await.unwrap();
    assert!(matches!(session.act(&home()).await, Err(PhoneError::Lost(_))));
    assert_eq!(pretend.asked("act").len(), 1, "nobody knows whether it has been done");
    session.act(&home()).await.unwrap();
}

#[tokio::test]
async fn after_a_hiccup_the_helper_learns_again_what_is_out_of_bounds() {
    let react = |what: &str, before| match (what, before) {
        ("look", 0) => HangUp,
        ("look", _) => Answer(SCREEN),
        _ => Answer("null"),
    };
    let pretend = phone("SERIAL0001", &[], react).await;
    let session = pretend.phones.session(&pretend.id).await.unwrap();
    let work = Work { out_of_bounds: vec!["com.example.bank".into()], ..Work::default() };
    let work = session.begin(work).await.unwrap();
    session.look().await.unwrap();
    let begun = pretend.asked("begin");
    assert_eq!(begun.len(), 2);
    assert!(begun.iter().all(|asked| asked.words["out_of_bounds"][0] == "com.example.bank"));
    work.end().await;
    assert_eq!(pretend.asked("end").len(), 1);
}

#[tokio::test]
async fn why_a_gesture_was_refused_arrives_as_it_was_meant() {
    let kinds = ["screen_changed", "gone", "taken_over"];
    let pretend = phone("SERIAL0001", &[], move |_, before| Refuse(kinds[before])).await;
    let session = pretend.phones.session(&pretend.id).await.unwrap();
    for error in [PhoneError::ScreenChanged, PhoneError::Gone, PhoneError::TakenOver] {
        assert_eq!(session.act(&home()).await, Err(error));
    }
}

#[tokio::test]
async fn a_finger_from_before_the_work_does_not_end_it() {
    let react = |what: &str, _| if what == "look" { Tell(r#""finger""#) } else { Answer("null") };
    let pretend = phone("SERIAL0001", &[], react).await;
    let session = pretend.phones.session(&pretend.id).await.unwrap();
    let mut news = session.news();
    let _ = session.look().await; // This is when the finger comes.
    assert_eq!(timeout(SOON, news.recv()).await.unwrap(), Ok(News::Finger));
    let work = session.begin(Work::default()).await.unwrap();
    assert!(timeout(Duration::from_millis(200), work.taken_over()).await.is_err());
    let _ = session.look().await;
    assert_eq!(timeout(SOON, work.taken_over()).await, Ok(PhoneError::TakenOver));
}

#[tokio::test]
async fn a_code_goes_beside_the_words_and_into_no_command() {
    let pretend = phone("SERIAL0001", &[], |_, _| Answer(r#"{"result":"open","wanted":"pin"}"#)).await;
    let session = pretend.phones.session(&pretend.id).await.unwrap();
    session.unlock(Some(&Code::pin("271828").unwrap())).await.unwrap();
    let asked = pretend.asked("unlock").remove(0);
    assert_eq!((asked.bytes.as_slice(), asked.words["kind"].as_str()), (b"271828".as_slice(), Some("pin")));
    let told = pretend.told.lock().unwrap();
    assert!(told.asked.iter().all(|asked| !asked.words.to_string().contains("271828")));
    assert!(told.commands.iter().all(|command| !command.contains("271828")));
}

#[tokio::test]
async fn a_code_is_not_sent_over_wifi_without_encryption() {
    let react = |_: &str, _| Answer(r#"{"result":"no_code","wanted":"pin"}"#);
    let pretend = phone("192.0.2.7:5555", &[], react).await;
    let session = pretend.phones.session(&pretend.id).await.unwrap();
    assert_eq!(session.phone().link, Link::WifiPlain);
    let code = Code::pin("271828").unwrap();
    assert_eq!(session.unlock(Some(&code)).await, Err(Locked::NotEncrypted));
    assert_eq!(pretend.asked("unlock")[0].bytes.len(), 0);
    assert_eq!(session.unlock(None).await, Err(Locked::NoCode { wanted: Some(CodeKind::Pin) }));
}

#[tokio::test]
async fn a_phone_that_cannot_make_video_is_filmed_picture_by_picture() {
    // The program that encodes the screen ends as soon as it is started here.
    let about = r#"{"generation":1,"micros":60000,"width":360,"height":760,"screen_width":1080,"screen_height":2280}"#;
    let pretend = phone("SERIAL0001", &[], move |what, _| {
        if what == "clock" { Answer("5") } else { Bytes(about, b"\xff\xd8 a picture") }
    })
    .await;
    let session = pretend.phones.session(&pretend.id).await.unwrap();
    let path = std::env::temp_dir().join(format!("tactotum-pictures-{}.mp4", std::process::id()));
    let film = session.film(&path, false);
    let mut viewer = timeout(SOON, session.view(720)).await.unwrap().unwrap();
    for _ in 0..3 {
        let frame = timeout(SOON, viewer.next()).await.unwrap().unwrap();
        assert_eq!((frame.kind, frame.key, frame.size.height), (FrameKind::Jpeg, true, 760));
    }
    let filmed = timeout(SOON, film.finish()).await.unwrap().unwrap();
    let read = Film::open(&filmed.path).unwrap();
    assert!(read.samples().len() >= 2);
    assert_eq!(read.read(0).unwrap(), b"\xff\xd8 a picture");
    std::fs::remove_file(&path).unwrap();
}

#[tokio::test]
async fn a_phone_that_is_not_there_has_no_session() {
    let pretend = phone("SERIAL0001", &[], |_, _| Answer(SCREEN)).await;
    let missing = tactotum_core::phone::PhoneId("SERIAL0002".into());
    assert_eq!(pretend.phones.session(&missing).await.unwrap_err(), Trouble::NotConnected);
}
