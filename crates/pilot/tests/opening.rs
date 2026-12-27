//! An app must open reliably, whatever page it was left on, and without costing its owner anything.

#![allow(clippy::unwrap_used, reason = "a test that cannot go on should stop")]

mod common;

use std::time::Duration;

use common::*;
use serde_json::{Value, json};
use tactotum_core::{
    gesture::{Gesture, Key},
    ports::Phone,
    route::Route,
    run::Outcome,
};
use tactotum_pilot::{Job, Models, Report};
use tactotum_testkit::{FakePhone, Pace, Trouble};

const SETTINGS: &str = "com.android.settings";
const DARK: &str = "Open the settings and switch the dark theme on. It is under Display.";
const CHATTER: &str = "com.example.chatter";

fn open(app: &str) -> Value {
    json!([{ "act": "open", "app": app }])
}

fn tap(on: &str) -> Value {
    json!([{ "act": "tap", "on": on }])
}

fn done(say: &str) -> Value {
    json!([{ "act": "done", "say": say }])
}

async fn dark_route() -> Route {
    let phone = FakePhone::default();
    let model =
        script([open("Settings"), tap("Display"), tap("Dark theme"), done("The dark theme is on now.")]);
    let report = fly(&phone, job(DARK), &models(&model)).await;
    is_done(&report);
    learned(&report)
}

/// A phone whose settings were left on a page that belongs to the home screen, two pages behind the first one.
async fn left_far_from_home() -> FakePhone {
    let phone = FakePhone::default();
    let model = script([open("Settings"), tap("Default apps"), tap("\"Settings\""), done("Seen.")]);
    is_done(&fly(&phone, job("Look at the settings of the home screen"), &models(&model)).await);
    let screen = phone.look().await.unwrap();
    assert!(screen.package != SETTINGS && screen.task == SETTINGS, "{} {}", screen.package, screen.task);
    phone
}

async fn walk(phone: &FakePhone, instructions: &str, route: &Route, unattended: bool) -> Report {
    let job = Job { route: Some(route.clone()), unattended, ..job(instructions) };
    fly(phone, job, &Models::default()).await
}

/// How often an app was opened at its first page.
fn afresh(phone: &FakePhone) -> usize {
    phone.done().iter().filter(|gesture| matches!(gesture, Gesture::Open { afresh: true, .. })).count()
}

fn is_dark(phone: &FakePhone) -> bool {
    phone.facts(SETTINGS)["dark"] == true
}

#[tokio::test(start_paused = true)]
async fn a_page_that_belongs_to_another_app_is_no_dead_end() {
    let route = dark_route().await;
    let phone = left_far_from_home().await;
    let report = walk(&phone, DARK, &route, false).await;
    is_done(&report);
    assert!(is_dark(&phone));
    assert_eq!(
        what(&report),
        ["Opened Settings", "Pressed back", "Pressed back", "Tapped “Display”", "Tapped “Dark theme”"]
    );
    assert_eq!(afresh(&phone), 0, "somebody may have begun something there");
    assert_eq!(learned(&report).in_words(), route.in_words());
}

#[tokio::test(start_paused = true)]
async fn if_nobody_was_using_the_phone_an_app_opens_at_its_first_page() {
    let route = dark_route().await;
    let phone = left_far_from_home().await;
    let began = tokio::time::Instant::now();
    let report = walk(&phone, DARK, &route, true).await;
    is_done(&report);
    assert_eq!(what(&report), ["Opened Settings", "Tapped “Display”", "Tapped “Dark theme”"]);
    assert_eq!(afresh(&phone), 1);
    assert!(is_dark(&phone));
    assert!(began.elapsed() < Duration::from_secs(2), "it took {:?}", began.elapsed());
}

#[tokio::test(start_paused = true)]
async fn an_app_that_does_not_go_back_is_opened_anew() {
    let route = dark_route().await;
    let phone = left_far_from_home().await;
    phone.trouble(Trouble { dead_back: true, ..Trouble::default() });
    let report = walk(&phone, DARK, &route, false).await;
    is_done(&report);
    assert!(is_dark(&phone));
    assert_eq!(phone.done().iter().filter(|gesture| **gesture == Gesture::Press(Key::Back)).count(), 1);
    assert_eq!(afresh(&phone), 1);
    assert_eq!(learned(&report).in_words(), route.in_words(), "the detour is no part of the route");
}

#[tokio::test(start_paused = true)]
async fn whoever_opens_an_app_that_is_in_front_gets_its_first_page() {
    let phone = left_far_from_home().await;
    let model = script([
        open("Settings"),
        // It is still on the page of the home screen, where there is no way to the dark theme.
        open("Settings"),
        tap("Display"),
        tap("Dark theme"),
        done("The dark theme is on now."),
    ]);
    let report = fly(&phone, job(DARK), &models(&model)).await;
    is_done(&report);
    assert!(is_dark(&phone));
    assert_eq!(afresh(&phone), 1);
    let fresh = FakePhone::default();
    is_done(&walk(&fresh, DARK, &learned(&report), true).await);
    assert!(is_dark(&fresh));
}

#[tokio::test(start_paused = true)]
async fn getting_lost_and_opening_the_app_once_more_is_not_learned() {
    let phone = FakePhone::default();
    let model = script([
        open("Settings"),
        tap("Default apps"),
        tap("\"Settings\""),
        open("Settings"),
        tap("Display"),
        tap("Dark theme"),
        done("The dark theme is on now."),
    ]);
    let report = fly(&phone, job(DARK), &models(&model)).await;
    is_done(&report);
    assert_eq!(learned(&report).in_words(), ["Open Settings", "Tap “Display”", "Tap “Dark theme”"]);
}

#[tokio::test(start_paused = true)]
async fn what_somebody_has_begun_to_write_is_not_given_up() {
    const LOOK: &str = "Write “See you” to Robin in Chatter, but do not send it.";
    let phone = FakePhone::default();
    let answers = || {
        script([
            open("Chatter"),
            tap("Robin"),
            json!([{ "act": "write", "on": "Write a message", "text": "See you" }]),
            open("Chatter"),
            done("It is written."),
            done("It is written."),
            done("It is written."),
        ])
    };
    is_done(&fly(&phone, job(LOOK), &models(&answers())).await);
    assert_eq!(afresh(&phone), 0);
    let draft = |screen: tactotum_core::screen::Screen| {
        screen.nodes.iter().any(|node| node.editable && node.text == "See you")
    };
    assert!(draft(phone.look().await.unwrap()));
    // Another task opens the same app a little later, while its owner is using the phone.
    let model = script([open("Chatter"), done("Chatter is open."), done("Chatter is open.")]);
    is_done(&fly(&phone, job("Open Chatter"), &models(&model)).await);
    assert_eq!(afresh(&phone), 0);
    assert!(draft(phone.look().await.unwrap()));
    assert_eq!(phone.facts(CHATTER)["Robin"], json!([]));
}

#[tokio::test(start_paused = true)]
async fn what_was_done_before_going_back_is_not_forgotten() {
    const BOTH: &str = "Switch the dark theme on and the Wi-Fi off.";
    let back = json!([{ "act": "key", "name": "back" }]);
    // Whoever goes back is asked once whether that is meant.
    for way_back in [vec![back.clone(), back], vec![open("Settings")]] {
        let phone = FakePhone::default();
        let mut answers = vec![open("Settings"), tap("Display"), tap("Dark theme")];
        answers.extend(way_back);
        answers.extend([
            tap("Network and internet"),
            tap("Wi-Fi"),
            done("The theme is dark, the Wi-Fi off."),
        ]);
        let model = script(answers);
        let report = fly(&phone, job(BOTH), &models(&model)).await;
        is_done(&report);
        let fresh = FakePhone::default();
        is_done(&walk(&fresh, BOTH, &learned(&report), true).await);
        let facts = fresh.facts(SETTINGS);
        assert_eq!((&facts["dark"], &facts["wifi"]), (&json!(true), &json!(false)), "{:?}", what(&report));
    }
}

#[tokio::test(start_paused = true)]
async fn a_phone_that_thinks_for_a_while_at_the_end_is_waited_for() {
    let route = dark_route().await;
    let phone = FakePhone::default();
    phone.pace(Pace { lag: Duration::from_millis(3_500), ..Pace::default() });
    is_done(&walk(&phone, DARK, &route, true).await);
    assert!(is_dark(&phone));
}

#[tokio::test(start_paused = true)]
async fn an_app_beneath_the_notices_is_not_in_front() {
    let notices = json!([{ "act": "key", "name": "notifications" }]);
    let phone = FakePhone::default();
    let model = script([
        open("Settings"),
        tap("Display"),
        notices.clone(),
        open("Settings"),
        tap("Dark theme"),
        done("The dark theme is on now."),
    ]);
    let report = fly(&phone, job(DARK), &models(&model)).await;
    is_done(&report);
    assert!(is_dark(&phone));
    assert_eq!(afresh(&phone), 0, "it was only covered");
    // Somebody has left them open, and a known route begins.
    let route = dark_route().await;
    let phone = FakePhone::default();
    let model = script([open("Settings"), notices, done("Seen."), done("Seen.")]);
    is_done(&fly(&phone, job("Open the notices over the settings"), &models(&model)).await);
    let report = walk(&phone, DARK, &route, false).await;
    is_done(&report);
    assert!(is_dark(&phone));
}

/// An app that has no process yet: Android says at once that it is its turn, and its window comes later.
#[tokio::test(start_paused = true)]
async fn the_window_from_before_is_not_the_app_that_was_opened() {
    // The line lies far down, so the first thing that a route does is to scroll whatever is in front.
    const LOOK: &str = "Open Settings and look at the developer options";
    let phone = FakePhone::default();
    let model = script([open("Settings"), tap("Developer options"), done("They are open.")]);
    let report = fly(&phone, job(LOOK), &models(&model)).await;
    is_done(&report);
    let route = learned(&report);
    for (late_millis, unattended) in [(300, true), (300, false), (3_000, true), (3_000, false)] {
        for begins_in in ["the home screen", "Lumen"] {
            let phone = FakePhone::default();
            if begins_in == "Lumen" {
                let model = script([open("Lumen"), done("Lumen is open."), done("Lumen is open.")]);
                is_done(&fly(&phone, job("Open Lumen"), &models(&model)).await);
            }
            phone.trouble(Trouble { late_millis, ..Trouble::default() });
            let again = walk(&phone, LOOK, &route, unattended).await;
            assert!(
                matches!(again.outcome, Outcome::Done(_)),
                "{late_millis} ms from {begins_in}: {:?} after {:?}",
                again.outcome,
                what(&again)
            );
            assert_eq!(again.steps.last().unwrap().what, "Tapped “Developer options”");
        }
    }
}

const RAIN: &str = "Play the playlist Rainy day in Tonic";

/// The first time, the app came up with another tab than the one that is needed.
async fn rain_route() -> Route {
    let phone = FakePhone::default();
    let model = script([open("Tonic"), tap("\"Home\""), done("Home is open."), done("Home is open.")]);
    is_done(&fly(&phone, job("Open the tab Home in Tonic"), &models(&model)).await);
    let playing = done("Rainy day is playing.");
    let model = script([open("Tonic"), tap("\"Library\""), tap("Rainy day"), tap("\"Play\""), playing]);
    let report = fly(&phone, job(RAIN), &models(&model)).await;
    is_done(&report);
    let route = learned(&report);
    assert_eq!(route.in_words()[1], "Tap “Library”");
    route
}

fn is_playing(phone: &FakePhone) {
    assert_eq!(phone.facts("com.example.tonic"), json!({ "playlist": "Rainy day", "playing": true }));
}

#[tokio::test(start_paused = true)]
async fn a_tab_that_is_open_already_is_not_opened_again() {
    let route = rain_route().await;
    for unattended in [true, false] {
        let phone = FakePhone::default();
        let began = tokio::time::Instant::now();
        let report = walk(&phone, RAIN, &route, unattended).await;
        is_done(&report);
        is_playing(&phone);
        assert_eq!(what(&report), ["Opened Tonic", "Tapped “Rainy day”", "Tapped “Play”"]);
        assert!(began.elapsed() < Duration::from_secs(3), "it took {:?}", began.elapsed());
        assert_eq!(learned(&report).in_words(), route.in_words(), "tomorrow it may be needed again");
    }
}

/// Then the tap changes nothing, but there is nothing to wait for either.
#[tokio::test(start_paused = true)]
async fn if_no_tab_says_that_it_is_open_the_way_goes_on_all_the_same() {
    let route = rain_route().await;
    let phone = FakePhone::default();
    phone.trouble(Trouble { mute_tabs: true, ..Trouble::default() });
    let began = tokio::time::Instant::now();
    let report = walk(&phone, RAIN, &route, true).await;
    is_done(&report);
    is_playing(&phone);
    assert_eq!(what(&report), ["Opened Tonic", "Tapped “Library”", "Tapped “Rainy day”", "Tapped “Play”"]);
    assert!(began.elapsed() < Duration::from_secs(5), "it took {:?}", began.elapsed());
}

#[tokio::test(start_paused = true)]
async fn an_open_tab_that_shows_another_page_leads_back_to_its_first() {
    let route = rain_route().await;
    let phone = FakePhone::default();
    let model = script([open("Tonic"), tap("Rainy day"), done("It is open."), done("It is open.")]);
    is_done(&fly(&phone, job("Open the playlist Rainy day in Tonic"), &models(&model)).await);
    let report = walk(&phone, RAIN, &route, false).await;
    is_done(&report);
    is_playing(&phone);
    assert!(what(&report).contains(&"Tapped “Library”".to_owned()), "{:?}", what(&report));
}

#[tokio::test(start_paused = true)]
async fn an_app_goes_by_its_name_even_if_its_icon_was_touched() {
    let phone = FakePhone::default();
    let model =
        script([tap("Settings"), tap("Display"), tap("Dark theme"), done("The dark theme is on now.")]);
    let report = fly(&phone, job(DARK), &models(&model)).await;
    is_done(&report);
    let route = learned(&report);
    assert_eq!(route.in_words()[0], "Open Settings");
    // One from the time before this was so.
    let mut old = route.clone();
    old.steps[0].deed =
        tactotum_core::route::RouteDeed::Open { package: SETTINGS.into(), label: String::new() };
    let report = walk(&FakePhone::default(), DARK, &old, true).await;
    is_done(&report);
    assert_eq!(what(&report)[0], "Opened Settings");
    assert_eq!(learned(&report).in_words(), route.in_words());
}
