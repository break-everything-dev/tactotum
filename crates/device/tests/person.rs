//! What a person does on the phone: touching it while we work, answering a notice, showing how something is done.
//! Needs an emulator, because only there a finger can be put on the glass from outside. See `phone.rs`.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used, clippy::print_stdout, dead_code)]

mod playground;

use std::time::{Duration, Instant};

use playground::{APP, Playground, find};
use tactotum_core::{
    demonstration::{Deed, Moment},
    gesture::{Gesture, Key},
    ports::{Phone as _, PhoneError},
    screen::Point,
};
use tactotum_device::{Answer, News, Notice, Work};
use tokio::time::timeout;

const LONG: Duration = Duration::from_secs(40);

#[tokio::test]
#[ignore = "needs an emulator"]
async fn a_finger_on_the_glass_ends_our_work_at_once() {
    let phone = Playground::at("list").await;
    let screen = phone.look().await;
    let work = phone.session.begin(Work::default()).await.unwrap();
    phone.tap(&screen, "Mark Row 1").await.unwrap();
    phone.says("Marked Row 1").await;
    let ours = timeout(Duration::from_millis(500), work.taken_over()).await;
    assert!(ours.is_err(), "our own finger is not a person");

    let begun = Instant::now();
    phone.finger_tap(find(&screen, "status").1.bounds.centre()).await;
    assert_eq!(timeout(LONG, work.taken_over()).await, Ok(PhoneError::TakenOver));
    println!("the finger was noticed after {:?}", begun.elapsed());
    let screen = phone.look().await;
    assert_eq!(phone.tap(&screen, "Mark Row 2").await, Err(PhoneError::TakenOver));
    assert!(phone.session.presence().await.unwrap().idle_seconds.unwrap() < 30);
    work.end().await;
    phone.tap(&screen, "Mark Row 2").await.unwrap();
    phone.says("Marked Row 2").await;
}

#[tokio::test]
#[ignore = "needs an emulator"]
async fn work_that_goes_on_despite_fingers_tells_of_them_and_goes_on() {
    let phone = Playground::at("list").await;
    let mut news = phone.session.news();
    let work = Work { despite_fingers: true, ..Work::default() };
    let work = phone.session.begin(work).await.unwrap();
    let screen = phone.look().await;
    phone.finger_tap(find(&screen, "status").1.bounds.centre()).await;
    let heard = async { while news.recv().await.unwrap() != News::Finger {} };
    timeout(LONG, heard).await.expect("the finger");
    phone.tap(&screen, "Mark Row 3").await.unwrap();
    phone.says("Marked Row 3").await;
    work.end().await;
}

#[tokio::test]
#[ignore = "needs an emulator"]
async fn a_notice_shows_buttons_and_tells_which_was_tapped() {
    let phone = Playground::at("list").await;
    let notice = Notice {
        title: "Tactotum starts “Evening lights” in 5 minutes".into(),
        text: "You can put it off".into(),
        buttons: true,
    };
    let mut posted = phone.session.notice(&notice).await.unwrap();
    let screen = phone.look().await;
    phone.act(&screen, Gesture::Press(Key::Notifications)).await.unwrap();
    // Behind the word there are letters that nobody sees, by which the helper knows its button.
    let is_later = |text: &str| text.to_lowercase().starts_with("later");
    phone.until("the buttons", |screen| screen.nodes.iter().any(|node| is_later(&node.text))).await;
    // The shade is still sliding down.
    phone.session.settle(Duration::from_millis(500), LONG).await.unwrap();
    let shade = phone.look().await;
    assert!(shade.nodes.iter().any(|node| node.text == notice.title));
    let later = shade.nodes.iter().find(|node| is_later(&node.text)).unwrap();
    println!("tapping {} {}", later.class, later.text.escape_unicode());
    phone.tap(&shade, &later.text.clone()).await.unwrap();
    assert_eq!(timeout(LONG, posted.answer()).await, Ok(Answer::Later));
    drop(posted);
    let end = Instant::now() + LONG;
    while phone.shell("dumpsys notification | grep -c 'NotificationRecord(.*tag=tactotum'").await != "0" {
        assert!(Instant::now() < end, "Android still has the notice");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    // Some versions keep what was tapped in the shade until it is closed.
    let screen = phone.look().await;
    phone.act(&screen, Gesture::Press(Key::Home)).await.unwrap();
    let screen = phone.until("the home screen", |screen| !screen.package.contains("systemui")).await;
    phone.act(&screen, Gesture::Press(Key::Notifications)).await.unwrap();
    let shade = phone.until("the shade", |screen| screen.package == "com.android.systemui").await;
    assert!(shade.nodes.iter().all(|node| node.text != notice.title), "it is gone");
    phone.act(&shade, Gesture::Press(Key::Home)).await.unwrap();
}

async fn next(showing: &mut tactotum_device::Showing) -> Moment {
    let moment = timeout(LONG, showing.next()).await.expect("nothing was noticed").unwrap();
    println!("{} ms: {:?}", moment.at_millis, moment.deed);
    moment
}

#[tokio::test]
#[ignore = "needs an emulator"]
async fn what_a_person_shows_is_told_with_the_screen_from_before() {
    let phone = Playground::at("list").await;
    let mut showing = phone.session.show().await.unwrap();
    let screen = phone.look().await;
    let row = find(&screen, "Row 2").1;
    phone.finger_tap(row.bounds.centre()).await;
    let moment = next(&mut showing).await;
    let Deed::Tapped { node: Some(node), .. } = moment.deed else { panic!("{:?}", moment.deed) };
    assert_eq!(Some(node), find(&moment.before, "Row 2").1.parent, "the row, not only its text");
    assert_eq!(find(&moment.before, "status").1.text, "Nothing yet", "as it was before the finger came down");
    phone.says("Tapped Row 2").await;

    let (from, to) = (Point { x: 360, y: 1100 }, Point { x: 360, y: 500 });
    phone.finger(from, true);
    for step in 1..=6 {
        phone.finger(Point { x: 360, y: from.y + (to.y - from.y) * step / 6 }, true);
    }
    phone.finger(to, false);
    let Deed::Swiped { from: began, to: ended, .. } = next(&mut showing).await.deed else {
        panic!("no swipe")
    };
    assert!((began.y - from.y).abs() < 20 && (ended.y - to.y).abs() < 20, "{began:?} {ended:?}");

    let all = showing.finish().await.unwrap();
    assert_eq!(all.moments.len(), 2);
    assert_eq!(all.last.unwrap().package, APP);
}

#[tokio::test]
#[ignore = "needs an emulator"]
async fn what_a_person_writes_is_told_once_and_passwords_never() {
    let phone = Playground::at("form").await;
    let screen = phone.look().await;
    let note = find(&screen, "note").1.bounds.centre();
    let mut showing = phone.session.show().await.unwrap();
    phone.finger_tap(note).await;
    assert!(matches!(next(&mut showing).await.deed, Deed::Tapped { .. }));
    phone.until("the keyboard", |screen| screen.keyboard).await;
    phone.shell("input text buy; input text %smilk").await;
    phone.until("the text", |screen| screen.nodes.iter().any(|node| node.text == "buy milk")).await;

    phone.type_by_hand(&phone.look().await, "secret", "opensesame").await;
    phone.session.settle(Duration::from_millis(500), LONG).await.unwrap();
    let all = showing.finish().await.unwrap();
    let wrote: Vec<_> = all
        .moments
        .iter()
        .filter_map(|moment| match &moment.deed {
            Deed::Wrote { node, text, secret } => Some((node.is_some(), text.as_str(), *secret)),
            _ => None,
        })
        .collect();
    assert_eq!(wrote, [(true, "buy milk", false), (true, "", true)]);
    assert!(!format!("{all:?}").contains("opensesame"));
}

#[tokio::test]
#[ignore = "needs an emulator"]
async fn a_tap_on_an_icon_is_told_as_the_app_that_it_opens() {
    let phone = Playground::at("list").await;
    let screen = phone.look().await;
    phone.act(&screen, Gesture::Press(Key::Home)).await.unwrap();
    phone.until("the home screen", |screen| screen.package != APP).await;
    phone.session.settle(Duration::from_millis(500), LONG).await.unwrap();
    let home = phone.look().await;
    let apps = phone.session.apps().await.unwrap();
    let icon = home.nodes.iter().find_map(|node| {
        let app = apps.iter().find(|app| app.label == node.text && node.clickable)?;
        Some((node.bounds.centre(), app.package.clone()))
    });
    let Some((place, package)) = icon else { return println!("this home screen has no icons to tap") };
    let mut showing = phone.session.show().await.unwrap();
    phone.finger_tap(place).await;
    assert_eq!(next(&mut showing).await.deed, Deed::Opened { package });
}
