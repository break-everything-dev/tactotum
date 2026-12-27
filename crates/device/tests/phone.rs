//! Does real things on a real Android, with our own app. `scripts/check-phone.sh` prepares everything and runs this.
//! One test at a time: there is only one screen.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used, clippy::print_stdout, dead_code)]

mod playground;

use std::time::{Duration, Instant};

use playground::{APP, Playground, find, target};
use tactotum_core::{
    gesture::{Direction, Gesture, Key, Target},
    ports::{Phone as _, PhoneError, Settled},
    screen::{Point, Screen},
};
use tactotum_device::Work;

const QUIET: Duration = Duration::from_millis(300);
const LONG: Duration = Duration::from_secs(20);

fn write(target: Option<Target>, text: &str, replace: bool) -> Gesture {
    Gesture::Write { target, text: text.into(), replace }
}

#[tokio::test]
#[ignore = "needs a phone"]
async fn a_finger_lands_on_the_thing_and_not_on_what_lies_in_its_middle() {
    let phone = Playground::at("list").await;
    let screen = phone.look().await;
    // The box in the middle of the row is a thing of its own.
    let row = find(&screen, "Row 3").1.parent.unwrap();
    phone.act(&screen, Gesture::Tap(Target::Node(row))).await.unwrap();
    let screen = phone.says("Tapped Row 3").await;
    phone.tap(&screen, "Mark Row 2").await.unwrap();
    let screen = phone.says("Marked Row 2").await;
    assert!(find(&screen, "Mark Row 2").1.checked);
    phone.act(&screen, Gesture::Hold(target(&screen, "Row 4"))).await.unwrap();
    phone.says("Held Row 4").await;
}

#[tokio::test]
#[ignore = "needs a phone"]
async fn a_list_moves_and_what_has_moved_away_is_not_touched() {
    let phone = Playground::at("list").await;
    let first = phone.look().await;
    let down = Gesture::Scroll { target: None, direction: Direction::Down };
    phone.act(&first, down).await.unwrap();
    let moved =
        phone.until("a later row", |screen| screen.nodes.iter().all(|node| node.text != "Row 1")).await;
    assert_eq!(moved.generation, first.generation, "the windows are the same");
    let error = phone.tap(&first, "Row 1").await.unwrap_err();
    assert_eq!(error, PhoneError::Gone);

    // What is still there is found in its new place. There has to be something, or rows would have been skipped.
    let rows = |screen: &Screen| -> Vec<String> {
        screen
            .nodes
            .iter()
            .filter(|node| node.text.starts_with("Row"))
            .map(|node| node.text.clone())
            .collect()
    };
    let (before, after) = (rows(&first), rows(&moved));
    println!("scrolled from {before:?} to {after:?}");
    let still = after.iter().find(|row| before.contains(row)).expect("no row was skipped");
    phone.tap(&first, still).await.unwrap();
    phone.says(&format!("Tapped {still}")).await;
    let moved = phone.look().await;
    // The title is called "list" as well. It cannot be moved, but it is clear what is meant.
    phone
        .act(&moved, Gesture::Scroll { target: Some(target(&moved, "list")), direction: Direction::Up })
        .await
        .unwrap();
    // Not quite as far as it came: a finger has to move a little before anything follows it.
    phone.until("an earlier row", |screen| screen.nodes.iter().any(|node| node.text == "Row 3")).await;
}

#[tokio::test]
#[ignore = "needs a phone"]
async fn a_dialogue_that_comes_by_itself_is_not_tapped_by_accident() {
    let phone = Playground::at("popup").await;
    let screen = phone.look().await;
    phone.tap(&screen, "In two seconds").await.unwrap();
    let before = phone.look().await;
    let place = find(&before, "Harmless 2").1.bounds.centre();
    let after =
        phone.until("the dialogue", |screen| screen.nodes.iter().any(|node| node.text == "Surprise")).await;
    assert!(after.generation > before.generation);
    for late in [Target::Point(place), target(&before, "Harmless 2")] {
        assert_eq!(phone.act(&before, Gesture::Tap(late)).await, Err(PhoneError::ScreenChanged));
    }
    assert_eq!(phone.act(&before, Gesture::Press(Key::Back)).await, Err(PhoneError::ScreenChanged));
    phone.tap(&after, "button1").await.unwrap();
    phone.says("Agreed").await;
}

#[tokio::test]
#[ignore = "needs a phone"]
async fn texts_in_any_script_arrive_and_the_clipboard_is_given_back() {
    let phone = Playground::at("form").await;
    let screen = phone.look().await;
    let text = "Grüße, 你好, שלום 🎈";
    phone.act(&screen, write(Some(target(&screen, "note")), text, true)).await.unwrap();
    let screen = phone.until("the note", |screen| screen.nodes.iter().any(|node| node.text == text)).await;
    phone.act(&screen, write(Some(target(&screen, "note")), " and more", false)).await.unwrap();
    let whole = format!("{text} and more");
    let screen = phone.until("more", |screen| screen.nodes.iter().any(|node| node.text == whole)).await;

    // This one only takes what is pasted or typed.
    phone.act(&screen, write(Some(target(&screen, "stubborn")), "né à 10 h", true)).await.unwrap();
    let screen =
        phone.until("the paste", |screen| screen.nodes.iter().any(|node| node.text == "né à 10 h")).await;

    phone.act(&screen, write(Some(target(&screen, "search")), "teapots", true)).await.unwrap();
    let screen =
        phone.until("the word", |screen| screen.nodes.iter().any(|node| node.text == "teapots")).await;
    phone.act(&screen, Gesture::Press(Key::Enter)).await.unwrap();
    phone.says("Searched for teapots").await;
}

#[tokio::test]
#[ignore = "needs a phone"]
async fn a_password_is_never_told_even_when_the_app_shows_it() {
    let phone = Playground::at("form").await;
    let screen = phone.look().await;
    assert!(find(&screen, "secret").1.password);
    phone.type_by_hand(&screen, "secret", "opensesame").await;
    let screen = phone.look().await;
    phone.tap(&screen, "Show password").await.unwrap();
    phone.session.settle(QUIET, LONG).await.unwrap();
    let screen = phone.look().await;
    let secret = find(&screen, "secret").1;
    assert!(secret.password && secret.text.is_empty(), "{secret:?}");
    assert!(!format!("{screen:?}").contains("opensesame"));
    phone.tap(&screen, "Check secret").await.unwrap();
    phone.says("The secret has 10 characters").await;
}

#[tokio::test]
#[ignore = "needs a phone"]
async fn a_web_page_is_read_and_touched_like_everything_else() {
    let phone = Playground::at("web").await;
    let ready = |screen: &Screen| screen.nodes.iter().any(|node| node.text == "Press here");
    let screen = phone.until("the page", ready).await;
    phone.tap(&screen, "Press here").await.unwrap();
    let done = |screen: &Screen| screen.nodes.iter().any(|node| node.text == "Tapped in the page");
    phone.until("the answer of the page", done).await;
}

#[tokio::test]
#[ignore = "needs a phone"]
async fn what_draws_itself_is_seen_in_a_picture_and_touched_by_place() {
    let phone = Playground::at("canvas").await;
    let screen = phone.look().await;
    let picture = phone.session.picture(760).await.unwrap();
    assert_eq!(picture.size.height.max(picture.size.width), 760);
    assert_eq!(picture.screen, screen.size);
    assert!(picture.bytes.starts_with(&[0xff, 0xd8]), "a JPEG");
    let place = Point { x: screen.size.width / 2, y: screen.size.height / 3 };
    phone.act(&screen, Gesture::Tap(Target::Point(place))).await.unwrap();
    phone.says(&format!("Touched at {},{}", place.x, place.y)).await;
}

#[tokio::test]
#[ignore = "needs a phone"]
async fn something_that_never_stands_still_does_not_hold_us_up() {
    let phone = Playground::at("moving").await;
    let screen = phone.look().await;
    phone.tap(&screen, "Steady").await.unwrap();
    let begun = Instant::now();
    let settled = phone.session.settle(QUIET, LONG).await.unwrap();
    println!("settled on a ticking screen: {settled:?} after {:?}", begun.elapsed());
    assert_eq!(settled, Settled::Quiet, "a clock is recognised as such");
    phone.says("Tapped while it moved").await;
}

#[tokio::test]
#[ignore = "needs a phone"]
async fn an_app_is_opened_where_it_was_left() {
    let phone = Playground::at("list").await;
    let screen = phone.look().await;
    phone.tap(&screen, "Mark Row 1").await.unwrap();
    let screen = phone.says("Marked Row 1").await;
    phone.act(&screen, Gesture::Press(Key::Home)).await.unwrap();
    let screen = phone.until("the home screen", |screen| screen.package != APP).await;
    phone.act(&screen, Gesture::open(APP)).await.unwrap();
    phone.session.settle(QUIET, LONG).await.unwrap();
    let screen = phone.look().await;
    assert_eq!(screen.package, APP, "settling waits until the app is there");
    phone.says("Marked Row 1").await;
    let missing = Gesture::open("com.example.missing");
    let error = phone.act(&screen, missing).await.unwrap_err();
    assert_eq!(error, PhoneError::NoSuchApp("com.example.missing".into()));
}

/// Opens an app at its first page and gives back what is there, which is not what was there before.
async fn open_afresh(phone: &Playground, package: &str) -> Screen {
    let before = phone.look().await;
    let begun = Instant::now();
    phone.act(&before, Gesture::Open { package: package.into(), afresh: true }).await.unwrap();
    assert_eq!(phone.session.settle(QUIET, LONG).await.unwrap(), Settled::Quiet);
    let screen = phone.look().await;
    println!("{package} was opened afresh in {:?}, at {}", begun.elapsed(), screen.activity);
    assert!(screen.generation != before.generation && !screen.blank, "settling waits for the new page");
    assert_eq!((&*screen.package, &*screen.task), (package, package));
    screen
}

#[tokio::test]
#[ignore = "needs a phone"]
async fn an_app_opened_afresh_begins_at_its_first_page_even_if_it_is_in_front() {
    let phone = Playground::at("list").await;
    let screen = phone.look().await;
    phone.tap(&screen, "Mark Row 1").await.unwrap();
    phone.says("Marked Row 1").await;
    let screen = open_afresh(&phone, APP).await;
    assert_eq!(find(&screen, "status").1.text, "Nothing yet");
    find(&screen, "foreign"); // It is the list of all screens, with which our app begins.
}

#[tokio::test]
#[ignore = "needs a phone"]
async fn a_page_of_somebody_else_is_told_with_the_app_that_it_was_opened_from() {
    const SETTINGS: &str = "com.android.settings";
    let phone = Playground::at("foreign").await;
    let screen = phone.look().await;
    assert_eq!(screen.task, APP);
    phone.tap(&screen, "A page of the settings").await.unwrap();
    let screen = phone.until("the settings", |screen| screen.package == SETTINGS).await;
    assert_eq!(screen.task, APP);
    let work = Work { out_of_bounds: vec![APP.into()], ..Work::default() };
    let work = phone.session.begin(work).await.unwrap();
    let refused = Err(PhoneError::OutOfBounds(APP.into()));
    assert_eq!(phone.act(&screen, Gesture::Press(Key::Back)).await, refused);
    work.end().await;
    find(&open_afresh(&phone, APP).await, "foreign");

    // The settings themselves, left at a page that is not theirs on most versions.
    let first = open_afresh(&phone, SETTINGS).await.activity;
    phone.shell("am start -W -a android.settings.MANAGE_DEFAULT_APPS_SETTINGS").await;
    let screen = phone.until("the default apps", |screen| screen.activity != first && !screen.blank).await;
    println!("the default apps are a page of {} in the task of {}", screen.package, screen.task);
    assert_eq!(open_afresh(&phone, SETTINGS).await.activity, first);
}

/// Android lets no finger through while one app takes the place of another. That is no reason to give up.
#[tokio::test]
#[ignore = "needs a phone"]
async fn a_touch_while_the_windows_change_is_told_as_a_change() {
    const SETTINGS: &str = "com.android.settings";
    let phone = Playground::at("list").await;
    for _ in 0..6 {
        let screen = phone.look().await;
        phone.act(&screen, Gesture::Press(Key::Home)).await.unwrap();
        phone.until("the home screen", |screen| ![APP, SETTINGS].contains(&&*screen.package)).await;
        phone.shell(&format!("am force-stop {SETTINGS}")).await; // Then it takes longer to come.
        phone.session.settle(QUIET, LONG).await.unwrap();
        let home = phone.look().await;
        phone.act(&home, Gesture::open(SETTINGS)).await.unwrap();
        let between = phone.look().await;
        if between.package != between.task {
            assert_eq!(between.activity, "", "the page of one app and the window of another");
        }
        let place = Point { x: between.size.width / 2, y: between.size.height / 2 };
        let begun = Instant::now();
        let answer = phone.act(&between, Gesture::Tap(Target::Point(place))).await;
        println!(
            "a touch on {} in the task of {}: {answer:?} after {:?}",
            between.package,
            between.task,
            begun.elapsed()
        );
        assert!(matches!(answer, Ok(()) | Err(PhoneError::ScreenChanged | PhoneError::Gone)), "{answer:?}");
        phone.session.settle(QUIET, LONG).await.unwrap();
    }
    // The ones that were lost are not in the way of the next.
    phone.open("list").await;
    let screen = phone.look().await;
    phone.tap(&screen, "Mark Row 1").await.unwrap();
    phone.says("Marked Row 1").await;
}

/// It can be seen, and its window is the one in front, but Android lets no finger through yet.
#[tokio::test]
#[ignore = "needs a phone"]
async fn a_page_that_still_slides_in_is_touched_as_soon_as_it_can_be() {
    let phone = Playground::at("foreign").await;
    let scale = phone.shell("settings get global transition_animation_scale").await;
    phone.shell("settings put global transition_animation_scale 1").await;
    for gesture in ["tap", "double tap", "hold", "swipe"] {
        phone.open("foreign").await;
        let screen = phone.look().await;
        phone.tap(&screen, "A page that takes its time").await.unwrap();
        let there = |screen: &Screen| screen.nodes.iter().any(|node| node.description == "Mark Row 1");
        let begun = Instant::now();
        let mut screen = phone.look().await;
        while !there(&screen) {
            assert!(begun.elapsed() < LONG, "the page does not come");
            screen = phone.look().await;
        }
        let row = target(&screen, "Mark Row 1");
        let place =
            |part: u32| Point { x: screen.size.width / 2, y: screen.size.height * part.cast_signed() / 10 };
        let begun = Instant::now();
        let answer = match gesture {
            "tap" => phone.act(&screen, Gesture::Tap(row)).await,
            "double tap" => phone.act(&screen, Gesture::DoubleTap(row)).await,
            "hold" => phone.act(&screen, Gesture::Hold(row)).await,
            _ => {
                let (from, to) = (place(8), place(2));
                phone.act(&screen, Gesture::Swipe { from, to, millis: 200 }).await
            }
        };
        if gesture == "swipe" && answer == Err(PhoneError::ScreenChanged) {
            println!("the swipe began at another thing by the time that it was let through");
            continue;
        }
        println!("{gesture} on a page that slides in: {answer:?} after {:?}", begun.elapsed());
        answer.unwrap();
        if gesture == "swipe" {
            phone.until("other rows", |screen| !there(screen)).await;
        } else {
            phone.says("Marked Row 1").await;
        }
    }
    phone.shell(&format!("settings put global transition_animation_scale {}", scale.trim())).await;
}

#[tokio::test]
#[ignore = "needs a phone"]
async fn an_app_that_is_out_of_bounds_is_neither_opened_nor_touched() {
    let phone = Playground::at("list").await;
    let screen = phone.look().await;
    let work = Work { out_of_bounds: vec![APP.into()], ..Work::default() };
    let work = phone.session.begin(work).await.unwrap();
    let refused = Err(PhoneError::OutOfBounds(APP.into()));
    // The guard of this test has let it through. The helper looks once more.
    assert_eq!(phone.tap(&screen, "Mark Row 1").await, refused);
    assert_eq!(phone.act(&screen, Gesture::open(APP)).await, refused);
    assert_eq!(phone.act(&screen, Gesture::Press(Key::Back)).await, refused);
    let screen = phone.look().await;
    assert_eq!(find(&screen, "status").1.text, "Nothing yet");
    phone.act(&screen, Gesture::Press(Key::Home)).await.unwrap();
    phone.until("the way out", |screen| screen.package != APP).await;
    work.end().await;
}

#[tokio::test]
#[ignore = "needs a phone"]
async fn apps_tell_their_names_and_what_they_have_to_do_with_money() {
    let phone = Playground::at("").await;
    let apps = phone.session.apps().await.unwrap();
    let ours = apps.iter().find(|app| app.package == APP).unwrap();
    assert_eq!(ours.label, "Playground");
    assert!(ours.money.opens_payment_links && !ours.money.pays_by_nfc);
    let others = apps.iter().filter(|app| app.package != APP);
    assert!(others.clone().count() > 2);
    assert!(others.clone().all(|app| !app.label.is_empty()));
}

#[tokio::test]
#[ignore = "needs a phone"]
async fn an_app_that_forbids_pictures_is_known_before_one_is_taken() {
    let phone = Playground::at("list").await;
    assert!(!phone.look().await.secret);
    phone.open("secure").await;
    let screen = phone.look().await;
    assert!(screen.secret);
    phone.tap(&screen, "Nobody may take pictures").await.unwrap();
    phone.says("Tapped in secret").await;
}
