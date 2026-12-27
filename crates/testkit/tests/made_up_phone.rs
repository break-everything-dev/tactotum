//! The made-up phone behaves like a real one, for better and for worse.

#![allow(clippy::unwrap_used, reason = "a test that cannot go on should stop")]

use std::time::Duration;

use tactotum_core::{
    gesture::{Direction, Gesture, Key, Target},
    guard::Guard,
    phone::App,
    ports::{Phone, PhoneError, Settled},
    screen::{NodeId, Screen},
    settings::Settings,
    task::Allowed,
};
use tactotum_testkit::{Dress, FakePhone, HOME, Language, SCREEN, Trouble};

const QUIET: Duration = Duration::from_millis(150);
const LIMIT: Duration = Duration::from_secs(2);

/// Lets everything through that a test on a made-up phone may want.
async fn act(phone: &FakePhone, screen: &Screen, gesture: Gesture) -> Result<(), PhoneError> {
    let everything = Allowed { send: true, delete: true, apps: Vec::new() };
    let guard = Guard::new(&[], &Settings::default());
    phone.act(&guard.clear(screen, gesture, &everything).unwrap()).await
}

async fn settled(phone: &FakePhone) -> Screen {
    phone.settle(QUIET, LIMIT).await.unwrap();
    phone.look().await.unwrap()
}

fn find(screen: &Screen, text: &str) -> Option<NodeId> {
    screen.iter().find(|(_, node)| node.text == text || node.description == text).map(|(id, _)| id)
}

async fn open(phone: &FakePhone, package: &str) -> Screen {
    let screen = phone.look().await.unwrap();
    act(phone, &screen, Gesture::open(package)).await.unwrap();
    settled(phone).await
}

async fn tap(phone: &FakePhone, screen: &Screen, text: &str) -> Screen {
    let node = find(screen, text).unwrap_or_else(|| panic!("there is no {text}"));
    act(phone, screen, Gesture::Tap(Target::Node(node))).await.unwrap();
    settled(phone).await
}

#[tokio::test(start_paused = true)]
async fn a_lamp_can_be_switched_on() {
    let phone = FakePhone::default();
    let screen = open(&phone, "com.example.lumen").await;
    let screen = tap(&phone, &screen, "Living room").await;
    let switch = screen.iter().find(|(_, node)| node.checkable && !node.checked).unwrap().0;
    act(&phone, &screen, Gesture::Tap(Target::Node(switch))).await.unwrap();
    let screen = settled(&phone).await;
    assert!(screen.node(switch).unwrap().checked);
    assert_eq!(phone.facts("com.example.lumen")["Living room"]["Ceiling lamp"], true);
}

#[tokio::test(start_paused = true)]
async fn the_screen_follows_a_little_later_than_the_finger() {
    let phone = FakePhone::default();
    let before = phone.look().await.unwrap();
    act(&phone, &before, Gesture::open("com.example.lumen")).await.unwrap();
    assert_eq!(phone.look().await.unwrap().package, HOME);
    assert_eq!(phone.settle(QUIET, LIMIT).await, Ok(Settled::Quiet));
    let after = phone.look().await.unwrap();
    assert_eq!(after.package, "com.example.lumen");
    assert!(after.generation > before.generation);
}

#[tokio::test(start_paused = true)]
async fn what_was_meant_for_another_window_is_refused() {
    let phone = FakePhone::default();
    let home = phone.look().await.unwrap();
    open(&phone, "com.example.lumen").await;
    let late = act(&phone, &home, Gesture::Press(Key::Back)).await;
    assert_eq!(late, Err(PhoneError::ScreenChanged));
}

#[tokio::test(start_paused = true)]
async fn music_never_stands_still() {
    let phone = FakePhone::default();
    let screen = open(&phone, "com.example.tonic").await;
    let screen = tap(&phone, &screen, "Rainy day").await;
    tap(&phone, &screen, "Play").await;
    assert_eq!(phone.settle(QUIET, LIMIT).await, Ok(Settled::StillMoving));
}

#[tokio::test(start_paused = true)]
async fn a_long_list_has_to_be_scrolled() {
    let phone = FakePhone::default();
    let screen = open(&phone, "com.example.tonic").await;
    assert_eq!(find(&screen, "Evening calm"), None);
    act(&phone, &screen, Gesture::Scroll { target: None, direction: Direction::Down }).await.unwrap();
    assert!(find(&settled(&phone).await, "Evening calm").is_some());
}

#[tokio::test(start_paused = true)]
async fn an_advertisement_can_only_be_closed_after_a_while() {
    let phone = FakePhone::default();
    phone.trouble(Trouble { adverts: 100, ..Trouble::default() });
    let screen = open(&phone, "com.example.gems").await;
    let screen = tap(&phone, &screen, "Play").await;
    assert!(find(&screen, "Install").is_some());
    assert_eq!(find(&screen, "Close"), None);
    tokio::time::sleep(Duration::from_secs(3)).await;
    let screen = settled(&phone).await;
    let screen = tap(&phone, &screen, "Close").await;
    assert!(find(&screen, "Middle").is_some());
}

#[tokio::test(start_paused = true)]
async fn an_update_renames_and_moves_everything_and_a_translation_says_it_differently() {
    let phone = FakePhone::default();
    let before = open(&phone, "com.example.lumen").await;
    phone.dress("com.example.lumen", Dress { updated: true, language: Language::German });
    let after = settled(&phone).await;
    let old = before.node(find(&before, "Kitchen").unwrap()).unwrap();
    let new = after.node(find(&after, "Küche").unwrap()).unwrap();
    assert_ne!(old.name, new.name);
    assert_ne!(old.bounds, new.bounds);
}

#[tokio::test(start_paused = true)]
async fn a_canvas_says_nothing_in_the_list_and_everything_in_the_picture() {
    let phone = FakePhone::default();
    let screen = open(&phone, "com.example.mosaic").await;
    assert!(screen.nodes.iter().all(|node| node.text.is_empty() && node.description.is_empty()));
    let picture = phone.picture(1000).await.unwrap();
    assert_eq!((picture.size.width, picture.size.height, picture.screen), (450, 1000, SCREEN));
    assert!(picture.bytes.starts_with(b"\x89PNG"));
    let drawn = phone.peek();
    let (area, _) = drawn.spots.iter().find(|(_, key)| key == "start").unwrap();
    act(&phone, &screen, Gesture::Tap(Target::Point(area.centre()))).await.unwrap();
    settled(&phone).await;
    let screen = phone.look().await.unwrap();
    let (area, _) = phone.peek().spots.iter().find(|(_, key)| key == "water").unwrap().clone();
    act(&phone, &screen, Gesture::Tap(Target::Point(area.centre()))).await.unwrap();
    assert_eq!(phone.facts("com.example.mosaic")["watered"], true);
}

#[tokio::test(start_paused = true)]
async fn it_stumbles_when_it_is_told_to() {
    let phone = FakePhone::default();
    phone.trouble(Trouble {
        crash_after: Some(2),
        vanish_at: Some(4),
        taken_over_at: Some(6),
        ..Trouble::default()
    });
    let screen = open(&phone, "com.example.lumen").await;
    let screen = tap(&phone, &screen, "Kitchen").await;
    assert!(find(&screen, "Lumen has stopped").is_some());
    let screen = tap(&phone, &screen, "Close app").await;
    assert_eq!(screen.package, HOME);
    let icon = find(&screen, "Lumen").unwrap();
    let gone = act(&phone, &screen, Gesture::Tap(Target::Node(icon))).await;
    assert_eq!(gone, Err(PhoneError::Gone));
    open(&phone, "com.example.lumen").await;
    let screen = phone.look().await.unwrap();
    let taken = act(&phone, &screen, Gesture::Press(Key::Back)).await;
    assert_eq!(taken, Err(PhoneError::TakenOver));
}

#[tokio::test(start_paused = true)]
async fn icons_can_be_put_into_another_order() {
    let phone = FakePhone::default();
    let first = |screen: &Screen| screen.nodes.iter().find(|node| node.clickable).unwrap().text.clone();
    assert_eq!(first(&phone.look().await.unwrap()), "Lumen");
    phone.arrange_home(&["com.example.tonic", "com.example.lumen"]);
    assert_eq!(first(&phone.look().await.unwrap()), "Tonic");
    let labels: Vec<App> = phone.apps().await.unwrap();
    assert_eq!(labels.len(), 8);
}

#[tokio::test(start_paused = true)]
async fn an_app_opens_where_it_was_left_unless_it_is_opened_afresh() {
    const SETTINGS: &str = "com.android.settings";
    let phone = FakePhone::default();
    let screen = open(&phone, SETTINGS).await;
    let defaults = tap(&phone, &screen, "Default apps").await;
    assert_eq!((defaults.task.as_str(), defaults.package == SETTINGS), (SETTINGS, false));
    let left = tap(&phone, &defaults, "Settings").await;
    assert_eq!((left.package.as_str(), left.task.as_str()), (HOME, SETTINGS));
    assert_eq!(open(&phone, SETTINGS).await.package, HOME, "it is still where it was");
    let afresh = Gesture::Open { package: SETTINGS.into(), afresh: true };
    act(&phone, &left, afresh).await.unwrap();
    let now = settled(&phone).await;
    assert_eq!((now.package.as_str(), now.task.as_str()), (SETTINGS, SETTINGS));
    assert!(now.generation > left.generation);
}
