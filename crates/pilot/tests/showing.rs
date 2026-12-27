//! A person shows how something is done, and gets instructions to look over and a route that works at once.

#![allow(clippy::unwrap_used, reason = "a test that cannot go on should stop")]

mod common;

use std::time::Duration;

use common::*;
use serde_json::json;
use tactotum_core::{
    demonstration::{Deed, Demonstration, Moment},
    gesture::{Direction, Gesture, Key, Target},
    guard::Guard,
    ports::Phone,
    screen::{NodeId, Point, Screen},
    settings::Settings,
    task::Allowed,
};
use tactotum_pilot::{Job, Lesson, Models, learn};
use tactotum_testkit::{FakePhone, HOME};

/// Somebody with a finger.
struct Person {
    phone: FakePhone,
    shown: Demonstration,
}

impl Person {
    fn new() -> Self {
        Self { phone: FakePhone::default(), shown: Demonstration::default() }
    }

    async fn screen(&self) -> Screen {
        self.phone.settle(Duration::from_millis(150), Duration::from_secs(2)).await.unwrap();
        self.phone.look().await.unwrap()
    }

    async fn does(&mut self, before: Screen, deed: Deed, gesture: Gesture) {
        let everything = Allowed { send: true, delete: true, apps: Vec::new() };
        // A person may do whatever it likes; this guard only knows what everybody knows.
        let guard = Guard::new(
            &[],
            &Settings { harmless: vec!["com.example.examplebank".into()], ..Settings::default() },
        );
        if let Ok(cleared) = guard.clear(&before, gesture, &everything) {
            self.phone.act(&cleared).await.unwrap();
        }
        let at_millis = self.shown.moments.len() as u64 * 1_500;
        self.shown.moments.push(Moment { at_millis, before, deed });
        self.shown.last = Some(self.screen().await);
    }

    async fn taps(&mut self, text: &str) -> &mut Self {
        let screen = self.screen().await;
        let tree = tactotum_core::screen::tree::Tree::new(&screen);
        let (id, _) = screen
            .iter()
            .find(|(id, node)| node.touchable() && (tree.label(*id).starts_with(text) || node.hint == text))
            .unwrap_or_else(|| panic!("{text}"));
        let at = screen.node(id).unwrap().bounds.centre();
        let from_home = screen.package == HOME;
        self.does(screen, Deed::Tapped { at, node: Some(id) }, Gesture::Tap(Target::Node(id))).await;
        if from_home {
            let before = self.shown.moments.last().unwrap().before.clone();
            let package = self.shown.last.as_ref().unwrap().package.clone();
            self.shown.moments.push(Moment { at_millis: 0, before, deed: Deed::Opened { package } });
        }
        self
    }

    async fn writes(&mut self, text: &str) -> &mut Self {
        let screen = self.screen().await;
        let (id, _) = screen.iter().find(|(_, node)| node.focused).unwrap();
        let gesture = Gesture::Write { target: Some(Target::Node(id)), text: text.into(), replace: true };
        self.does(screen, Deed::Wrote { node: Some(id), text: text.into(), secret: false }, gesture).await;
        self
    }

    async fn draws(&mut self, from: Point, to: Point) -> &mut Self {
        let screen = self.screen().await;
        self.does(screen, Deed::Swiped { from, to, millis: 300 }, Gesture::Swipe { from, to, millis: 300 })
            .await;
        self
    }

    async fn lesson(&self, models: &Models) -> Lesson {
        learn(&self.shown, &self.phone.apps().await.unwrap(), models).await
    }
}

async fn first_run(lesson: &Lesson) -> (FakePhone, tactotum_pilot::Report) {
    let phone = FakePhone::default();
    let mut job = Job { route: Some(lesson.route.clone()), ..job(&lesson.instructions) };
    job.allowed.send = true;
    let report = fly(&phone, job, &Models::default()).await;
    (phone, report)
}

#[tokio::test(start_paused = true)]
async fn what_was_shown_becomes_instructions_and_a_route() {
    let mut person = Person::new();
    person.taps("Lumen").await.taps("Living room").await.taps("Ceiling lamp").await;
    let lesson = person.lesson(&Models::default()).await;
    assert_eq!(lesson.title, "Lumen: Ceiling lamp");
    assert_eq!(lesson.instructions, "Open Lumen. Tap “Living room”. Switch on “Ceiling lamp”.");
    assert_eq!(lesson.steps, ["Open Lumen", "Tap “Living room”", "Tap “Ceiling lamp”"]);
    let (phone, report) = first_run(&lesson).await;
    is_done(&report);
    assert!(lamp_is_on(&phone));
    assert_eq!(report.effort.questions, 0, "the first run is as quick as the tenth");
}

#[tokio::test(start_paused = true)]
async fn mistakes_and_detours_are_left_out() {
    let mut person = Person::new();
    person.taps("Lumen").await.taps("Kitchen").await;
    let screen = person.screen().await;
    person.does(screen, Deed::Pressed(Key::Back), Gesture::Press(Key::Back)).await;
    person.taps("Living room").await.taps("Ceiling lamp").await;
    let lesson = person.lesson(&Models::default()).await;
    assert_eq!(lesson.steps, ["Open Lumen", "Tap “Living room”", "Tap “Ceiling lamp”"]);
}

#[tokio::test(start_paused = true)]
async fn writing_and_sending_comes_with_a_warning() {
    let mut person = Person::new();
    person.taps("Chatter").await.taps("Robin").await.taps("Write a message").await;
    person.writes("Happy Monday!").await.taps("Send").await;
    let lesson = person.lesson(&Models::default()).await;
    assert_eq!(
        lesson.steps,
        ["Open Chatter", "Tap “Robin”", "Write “Happy Monday!” into “Write a message”", "Tap “Send”"]
    );
    assert!(
        lesson.doubts.iter().any(|doubt| doubt.starts_with("“Send” sends something.")),
        "{:#?}",
        lesson.doubts
    );
    assert!(lesson.doubts.iter().any(|doubt| doubt.contains("depend on the day")), "{:#?}", lesson.doubts);
    assert!(
        lesson.doubts.iter().any(|doubt| doubt.contains("chosen “Robin” from a list")),
        "{:#?}",
        lesson.doubts
    );
    let (phone, report) = first_run(&lesson).await;
    is_done(&report);
    assert_eq!(phone.facts("com.example.chatter")["Robin"], json!(["Happy Monday!"]));
}

#[tokio::test(start_paused = true)]
async fn a_finger_drawn_over_a_list_scrolls_it() {
    let mut person = Person::new();
    person.taps("Tonic").await;
    person.draws(Point { x: 500, y: 1900 }, Point { x: 500, y: 600 }).await;
    person.draws(Point { x: 500, y: 1900 }, Point { x: 500, y: 600 }).await;
    person.taps("Evening calm").await.taps("Play").await;
    let lesson = person.lesson(&Models::default()).await;
    let scrolls = lesson.route.steps.iter().filter(|step| {
        matches!(step.deed, tactotum_core::route::RouteDeed::Scroll { direction: Direction::Down, .. })
    });
    assert_eq!(scrolls.count(), 1);
    let (phone, report) = first_run(&lesson).await;
    is_done(&report);
    assert_eq!(phone.facts("com.example.tonic")["playing"], true);
}

#[tokio::test(start_paused = true)]
async fn what_is_about_money_is_cut_off() {
    let mut person = Person::new();
    person.taps("Bazaar").await.taps("Teapot, blue").await.taps("Buy now").await;
    let lesson = person.lesson(&Models::default()).await;
    assert_eq!(lesson.steps, ["Open Bazaar", "Tap “Teapot, blue”"]);
    assert!(
        lesson.doubts.iter().any(|doubt| doubt.contains("money, which is never done")),
        "{:#?}",
        lesson.doubts
    );
}

#[tokio::test(start_paused = true)]
async fn passwords_are_never_learned() {
    let mut person = Person::new();
    person.taps("Tonic").await.taps("Profile").await;
    let screen = person.screen().await;
    let (id, _) = screen.iter().find(|(_, node)| node.password).unwrap();
    // The device never says what was typed.
    person.shown.moments.push(Moment {
        at_millis: 9,
        before: screen,
        deed: Deed::Wrote { node: Some(id), text: String::new(), secret: true },
    });
    let lesson = person.lesson(&Models::default()).await;
    assert_eq!(lesson.steps, ["Open Tonic", "Tap “Profile”"]);
    assert!(
        lesson.doubts.iter().any(|doubt| doubt.starts_with("You have typed a password")),
        "{:#?}",
        lesson.doubts
    );
}

#[tokio::test(start_paused = true)]
async fn what_is_only_painted_has_to_be_described() {
    let mut person = Person::new();
    person.taps("Mosaic").await;
    let screen = person.screen().await;
    let at = Point { x: 540, y: 1700 };
    person.does(screen, Deed::Tapped { at, node: Some(NodeId(0)) }, Gesture::Tap(Target::Point(at))).await;
    let lesson = person.lesson(&Models::default()).await;
    assert_eq!(lesson.steps, ["Open Mosaic", "Tap (say here what to touch)"]);
    assert!(lesson.doubts.iter().any(|doubt| doubt.contains("only painted")), "{:#?}", lesson.doubts);
}

#[tokio::test(start_paused = true)]
async fn a_model_finds_better_words_and_nothing_else() {
    let mut person = Person::new();
    person.taps("Lumen").await.taps("Living room").await.taps("Ceiling lamp").await;
    let better = json!({
        "title": "Light in the living room",
        "instructions": "In Lumen, switch on the ceiling lamp in the living room.",
        "result": "The ceiling lamp in the living room is on.",
    });
    let lesson = person.lesson(&models(&script([better]))).await;
    assert_eq!(lesson.title, "Light in the living room");
    assert_eq!(lesson.instructions, "In Lumen, switch on the ceiling lamp in the living room.");
    let (phone, report) = first_run(&lesson).await;
    assert!(lamp_is_on(&phone));
    assert_eq!(format!("{:?}", report.outcome), "Done(\"The ceiling lamp in the living room is on.\")");
}

#[tokio::test(start_paused = true)]
async fn a_model_that_forgets_what_matters_is_not_listened_to() {
    let mut person = Person::new();
    person.taps("Chatter").await.taps("Robin").await.taps("Write a message").await;
    person.writes("See you at eight").await.taps("Send").await;
    for instructions in ["Write to somebody.", "In Chatter, write “See you at nine” to Robin.", ""] {
        let model =
            script([json!({ "title": "A message", "instructions": instructions, "result": "Sent." })]);
        let lesson = person.lesson(&models(&model)).await;
        assert!(lesson.instructions.starts_with("Open Chatter. Tap “Robin”."), "{}", lesson.instructions);
    }
}

#[tokio::test(start_paused = true)]
async fn nothing_shown_is_nothing_learned() {
    let lesson = learn(&Demonstration::default(), &[], &models(&script([]))).await;
    assert_eq!((lesson.steps.len(), lesson.route.steps.len()), (0, 0));
}

/// A finger at the place of a text, and what the device says about it: the innermost thing there.
async fn touches(person: &mut Person, text: &str, beside: i32) {
    let screen = person.screen().await;
    let (_, node) = screen.iter().find(|(_, node)| node.says() == text).unwrap();
    let at = Point { x: node.bounds.centre().x + beside, y: node.bounds.centre().y };
    let node = screen.iter().filter(|(_, node)| node.bounds.contains(at)).last().map(|(id, _)| id);
    person.does(screen, Deed::Tapped { at, node }, Gesture::Tap(Target::Point(at))).await;
}

/// The room was left open, as apps are, and the home screen is touched like any other.
async fn away_and_back(person: &mut Person) {
    person.taps("Lumen").await.taps("Living room").await;
    let before = person.screen().await;
    person.does(before, Deed::Pressed(Key::Home), Gesture::Press(Key::Home)).await;
    person.shown.moments.clear();
}

#[tokio::test(start_paused = true)]
async fn nothing_is_forgotten_because_of_a_touch_that_did_nothing() {
    let mut person = Person::new();
    away_and_back(&mut person).await;
    touches(&mut person, "Lumen", 0).await;
    // Only the switch at the end of the line reacts, and not its text.
    touches(&mut person, "Ceiling lamp", 0).await;
    touches(&mut person, "All lights off", 0).await;
    let lesson = person.lesson(&Models::default()).await;
    assert_eq!(lesson.steps, ["Open Lumen", "Tap “All lights off”"]);
    assert_eq!(lesson.doubts.len(), 1, "{:#?}", lesson.doubts);
    assert!(lesson.doubts[0].starts_with("You have touched “Ceiling lamp”, and nothing has happened"));
}

#[tokio::test(start_paused = true)]
async fn a_switch_is_understood_wherever_it_is_touched() {
    let mut person = Person::new();
    away_and_back(&mut person).await;
    touches(&mut person, "Lumen", 0).await;
    touches(&mut person, "Ceiling lamp", 480).await;
    touches(&mut person, "All lights off", 0).await;
    let lesson = person.lesson(&Models::default()).await;
    assert_eq!(lesson.instructions, "Open Lumen. Switch on “Ceiling lamp”. Tap “All lights off”.");
    assert_eq!(lesson.doubts, [""; 0], "an app that is opened was not chosen from a list");
}

#[tokio::test(start_paused = true)]
async fn what_comes_after_something_painted_is_not_lost() {
    let mut person = Person::new();
    person.taps("Mosaic").await;
    let screen = person.screen().await;
    let at = Point { x: 540, y: 1700 };
    person.does(screen, Deed::Tapped { at, node: Some(NodeId(0)) }, Gesture::Tap(Target::Point(at))).await;
    let screen = person.screen().await;
    person.does(screen, Deed::Pressed(Key::Home), Gesture::Press(Key::Home)).await;
    touches(&mut person, "Tonic", 0).await;
    let lesson = person.lesson(&Models::default()).await;
    assert_eq!(lesson.steps, ["Open Mosaic", "Tap (say here what to touch)", "Open Tonic"]);
    assert!(lesson.route.steps.is_empty(), "nobody can walk a way with a gap in it");
}

#[tokio::test(start_paused = true)]
async fn sending_what_was_there_already_is_no_way_to_be_learned() {
    let mut person = Person::new();
    person.taps("Chatter").await.taps("Robin").await.taps("Write a message").await;
    person.writes("I am still angry").await;
    let chat = person.shown.moments.len() - 1;
    person.taps("Send").await;
    // It had been written before anybody was watching.
    person.shown.moments.remove(chat);
    let lesson = person.lesson(&Models::default()).await;
    assert!(lesson.route.steps.is_empty(), "{:?}", lesson.route.in_words());
    assert!(lesson.doubts.iter().any(|doubt| doubt.contains("I only send what I have written myself")));
}

#[tokio::test(start_paused = true)]
async fn a_long_text_is_in_the_instructions_to_the_last_letter() {
    const LONG: &str =
        "Happy birthday to you, dear Robin, and many happy returns of the day, from all of us at home!";
    let mut person = Person::new();
    person.taps("Chatter").await.taps("Robin").await.taps("Write a message").await;
    person.writes(LONG).await.taps("Send").await;
    let lesson = person.lesson(&Models::default()).await;
    assert!(lesson.instructions.contains(&format!("Write “{LONG}” into")), "{}", lesson.instructions);
}
