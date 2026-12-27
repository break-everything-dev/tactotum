//! A message only goes out if this run has written it. What its owner has begun is neither sent nor touched, and what a
//! run has written and not sent is taken out again.

#![allow(clippy::unwrap_used, reason = "a test that cannot go on should stop")]

mod common;

use std::time::Duration;

use common::*;
use serde_json::{Value, json};
use tactotum_core::{
    gesture::{Gesture, Target},
    guard::Guard,
    ports::Phone,
    route::{Route, RouteDeed},
    run::Outcome,
    settings::Settings,
    task::Allowed,
};
use tactotum_pilot::{Company, Job, Models, Report, RouteNews, Stop, run};
use tactotum_testkit::{FakePhone, Pace, Trouble};

const CHATTER: &str = "com.example.chatter";
const WEEKEND: &str = "Send Robin the message “Have a nice weekend!” in Chatter.";
const ANGRY: &str = "I am still angry";

fn chatter() -> Value {
    json!([{ "act": "open", "app": "Chatter" }])
}

fn tap(on: &str) -> Value {
    json!([{ "act": "tap", "on": on }])
}

fn write(text: &str) -> Value {
    json!([{ "act": "write", "on": "Write a message", "text": text }])
}

fn done(say: &str) -> Value {
    json!([{ "act": "done", "say": say }])
}

fn weekend() -> Vec<Value> {
    let send = tap("\"Send\"");
    vec![chatter(), tap("Robin"), write("Have a nice weekend!"), send, done("Robin has the message.")]
}

/// A task that may send without asking.
fn may_send(instructions: &str, route: Option<Route>) -> Job {
    let allowed = Allowed { send: true, ..Allowed::default() };
    Job { allowed, route, ..job(instructions) }
}

async fn weekend_route() -> Route {
    let report = fly(&FakePhone::default(), may_send(WEEKEND, None), &models(&script(weekend()))).await;
    is_done(&report);
    learned(&report)
}

/// The owner writes something with their own hands, and is called away.
async fn owner_writes(phone: &FakePhone, to: &str, text: &str) {
    let everything = Allowed { send: true, delete: true, apps: Vec::new() };
    let guard = Guard::new(&phone.apps().await.unwrap(), &Settings::default());
    for step in ["open", to, "Write a message"] {
        let screen = phone.look().await.unwrap();
        let found = || {
            let hint = |node: &tactotum_core::screen::Node| node.editable && step == "Write a message";
            let said = |node: &tactotum_core::screen::Node| node.says() == step || hint(node);
            let tree = tactotum_core::screen::tree::Tree::new(&screen);
            let (id, _) = screen.iter().filter(|(_, node)| said(node)).last().unwrap();
            Target::Node(tree.touched(id).unwrap())
        };
        let gesture = match step {
            "open" => Gesture::Open { package: CHATTER.into(), afresh: true },
            "Write a message" => Gesture::Write { target: Some(found()), text: text.into(), replace: true },
            _ => Gesture::Tap(found()),
        };
        phone.act(&guard.clear(&screen, gesture, &everything).unwrap()).await.unwrap();
        phone.settle(Duration::from_millis(150), Duration::from_secs(2)).await.unwrap();
    }
    assert_eq!(draft(phone, to), text);
}

fn draft(phone: &FakePhone, with: &str) -> String {
    phone.facts(CHATTER)["drafts"][with].as_str().unwrap().to_owned()
}

fn sent(phone: &FakePhone, to: &str) -> Value {
    phone.facts(CHATTER)[to].clone()
}

#[track_caller]
fn stops_because_of_a_draft(report: &Report) {
    assert!(
        matches!(&report.outcome, Outcome::NeedsYou(why) if why.starts_with("There is a draft of yours in Chatter (Robin).")),
        "{:?}",
        report.outcome
    );
}

/// What a first-time user went through: no to the first question, yes to the second, and then a draft of their own.
#[tokio::test(start_paused = true)]
async fn a_draft_of_the_owner_is_never_sent_by_a_known_route() {
    let phone = FakePhone::default();
    let no = Listener::default();
    let first = fly_with(&phone, job(WEEKEND), &models(&script(weekend())), &no).await;
    assert_eq!(*no.questions.lock().unwrap(), ["Send “Have a nice weekend!” in Chatter (Robin)"]);
    assert!(!matches!(first.outcome, Outcome::Done(_)));
    assert_eq!((sent(&phone, "Robin"), draft(&phone, "Robin")), (json!([]), String::new()));

    let yes = Listener { says_yes: true, ..Listener::default() };
    let second = fly_with(&phone, job(WEEKEND), &models(&script(weekend())), &yes).await;
    is_done(&second);
    let route = learned(&second);
    assert!(
        route.steps.iter().any(|step| matches!(step.deed, RouteDeed::Write { .. })),
        "{:?}",
        route.in_words()
    );

    owner_writes(&phone, "Robin", ANGRY).await;
    let third = fly(&phone, may_send(WEEKEND, Some(route)), &Models::default()).await;
    stops_because_of_a_draft(&third);
    assert_eq!(sent(&phone, "Robin"), json!(["Have a nice weekend!"]));
    assert_eq!(draft(&phone, "Robin"), ANGRY, "it is still there");
}

#[tokio::test(start_paused = true)]
async fn a_route_that_sends_without_writing_is_refused() {
    let mut route = weekend_route().await;
    route.steps.retain(|step| !matches!(step.deed, RouteDeed::Write { .. }));
    for text in [ANGRY, "Have a nice weekend!"] {
        let phone = FakePhone::default();
        owner_writes(&phone, "Robin", text).await;
        let report = fly(&phone, may_send(WEEKEND, Some(route.clone())), &Models::default()).await;
        assert!(!matches!(report.outcome, Outcome::Done(_)), "{:?}", report.outcome);
        assert_eq!((sent(&phone, "Robin"), draft(&phone, "Robin")), (json!([]), text.to_owned()));
    }
    // One from the time before this rule is not walked at all.
    let old = Route { version: 1, ..weekend_route().await };
    let report = fly(&FakePhone::default(), may_send(WEEKEND, Some(old)), &Models::default()).await;
    assert_eq!(report.steps.len(), 0);
}

#[tokio::test(start_paused = true)]
async fn a_model_cannot_send_a_draft_of_the_owner_either() {
    for answers in [
        vec![chatter(), tap("Robin"), tap("\"Send\""), done("Robin has the message.")],
        // Nor may it put its own words in their place.
        weekend(),
    ] {
        let phone = FakePhone::default();
        owner_writes(&phone, "Robin", ANGRY).await;
        phone.new_day();
        let report = fly(&phone, may_send(WEEKEND, None), &models(&script(answers))).await;
        stops_because_of_a_draft(&report);
        assert_eq!((sent(&phone, "Robin"), draft(&phone, "Robin")), (json!([]), ANGRY.to_owned()));
        assert!(matches!(report.route, RouteNews::Same));
    }
}

#[tokio::test(start_paused = true)]
async fn the_right_words_from_another_day_are_written_once_more() {
    let phone = FakePhone::default();
    owner_writes(&phone, "Robin", "Have a nice weekend!").await;
    // Whoever decides only sees that the text is there, and wants to send it.
    let model = script([tap("\"Send\""), done("Robin has the message.")]);
    let report = fly(&phone, may_send(WEEKEND, None), &models(&model)).await;
    is_done(&report);
    assert_eq!(sent(&phone, "Robin"), json!(["Have a nice weekend!"]));
    let route = learned(&report);
    assert!(
        route.steps.iter().any(|step| matches!(step.deed, RouteDeed::Write { .. })),
        "{:?}",
        route.in_words()
    );
}

#[tokio::test(start_paused = true)]
async fn a_run_that_gives_up_takes_its_words_along() {
    let phone = FakePhone::default();
    let mut answers = weekend();
    answers.truncate(3);
    answers.push(json!([{ "act": "give_up", "say": "I do not know how to go on." }]));
    let report = fly(&phone, may_send(WEEKEND, None), &models(&script(answers))).await;
    assert_eq!(report.outcome, Outcome::Failed("I do not know how to go on.".into()));
    assert_eq!((sent(&phone, "Robin"), draft(&phone, "Robin")), (json!([]), String::new()));
    assert_eq!(what(&report).last().unwrap(), "Emptied “Write a message”");
}

#[tokio::test(start_paused = true)]
async fn words_in_the_wrong_chat_do_not_stay_there() {
    let phone = FakePhone::default();
    let back = json!([{ "act": "key", "name": "back" }]);
    let mut answers = vec![chatter(), tap("Mum"), write("Have a nice weekend!")];
    // The first closes the keyboard.
    answers.extend([back.clone(), back.clone(), back]);
    answers.extend(weekend().into_iter().skip(1));
    let report = fly(&phone, may_send(WEEKEND, None), &models(&script(answers))).await;
    is_done(&report);
    assert_eq!((draft(&phone, "Mum"), sent(&phone, "Mum")), (String::new(), json!(["Not yet!"])));
    assert_eq!(sent(&phone, "Robin"), json!(["Have a nice weekend!"]));
}

#[tokio::test(start_paused = true)]
async fn whoever_only_wants_a_draft_gets_one() {
    const DRAFT: &str = "Write “See you” to Robin in Chatter, but do not send it.";
    let phone = FakePhone::default();
    let written = "It is written and not sent.";
    let model =
        script([chatter(), tap("Robin"), write("See you"), done(written), done(written), done(written)]);
    is_done(&fly(&phone, job(DRAFT), &models(&model)).await);
    assert_eq!(draft(&phone, "Robin"), "See you");
}

#[tokio::test(start_paused = true)]
async fn whoever_says_stop_is_told_what_is_left() {
    struct Stops(Stop);
    #[async_trait::async_trait]
    impl Company for Stops {
        fn step(&self, step: &tactotum_core::run::Step) {
            if step.what.starts_with("Wrote") {
                self.0.now("You have pressed stop.");
            }
        }
    }
    let phone = FakePhone::default();
    let company = Stops(Stop::default());
    let (guard, models) = (guard(&phone).await, models(&script(weekend())));
    let report = run(may_send(WEEKEND, None), &phone, &models, &guard, &company, &company.0).await;
    let Outcome::Stopped(why) = &report.outcome else { panic!("{:?}", report.outcome) };
    assert_eq!(
        why,
        "You have pressed stop. What I had written in Chatter (Robin) was not sent and may still stand in its field."
    );
    assert_eq!(draft(&phone, "Robin"), "Have a nice weekend!", "nobody touches the phone after a stop");
}

const EXACTLY: &str = "Have a nice weekend!";

/// Many messengers begin a new line with the enter key, and small models press it all the same.
fn weekend_with_enter() -> Vec<Value> {
    let write = json!([{ "act": "write", "on": "Write a message", "text": EXACTLY, "enter": true }]);
    vec![chatter(), tap("Robin"), write, tap("\"Send\""), done("Robin has the message.")]
}

#[tokio::test(start_paused = true)]
async fn a_new_line_is_no_message_and_does_not_go_along_with_one() {
    // The key does nothing in the one, and begins a new line in the other.
    for enter_breaks in [false, true] {
        let phone = FakePhone::default();
        phone.trouble(Trouble { enter_breaks, ..Trouble::default() });
        let report = fly(&phone, may_send(WEEKEND, None), &models(&script(weekend_with_enter()))).await;
        is_done(&report);
        assert_eq!(sent(&phone, "Robin"), json!([EXACTLY]), "{:?}", what(&report));
        assert_eq!(draft(&phone, "Robin"), "");
        let route = learned(&report);
        assert!(!route.in_words().iter().any(|step| step.contains("enter")), "{:?}", route.in_words());

        // The next day, without a model.
        let phone = FakePhone::default();
        phone.trouble(Trouble { enter_breaks, ..Trouble::default() });
        is_done(&fly(&phone, may_send(WEEKEND, Some(route)), &Models::default()).await);
        assert_eq!(sent(&phone, "Robin"), json!([EXACTLY]));
    }
}

#[tokio::test(start_paused = true)]
async fn one_yes_is_enough_if_the_enter_key_did_not_send() {
    let phone = FakePhone::default();
    phone.trouble(Trouble { enter_breaks: true, ..Trouble::default() });
    let yes = Listener { says_yes: true, ..Listener::default() };
    let report = fly_with(&phone, job(WEEKEND), &models(&script(weekend_with_enter())), &yes).await;
    is_done(&report);
    assert_eq!(sent(&phone, "Robin"), json!([EXACTLY]));
    assert_eq!(yes.questions.lock().unwrap().len(), 1, "{:?}", yes.questions.lock().unwrap());
}

#[tokio::test(start_paused = true)]
async fn a_text_that_did_not_go_is_taken_out_again() {
    let phone = FakePhone::default();
    phone.trouble(Trouble { enter_breaks: true, ..Trouble::default() });
    let mut answers = weekend_with_enter();
    answers.truncate(3);
    answers.push(json!([{ "act": "give_up", "say": "I do not know how to go on." }]));
    let report = fly(&phone, may_send(WEEKEND, None), &models(&script(answers))).await;
    assert!(matches!(report.outcome, Outcome::Failed(_)), "{:?}", report.outcome);
    assert_eq!((sent(&phone, "Robin"), draft(&phone, "Robin")), (json!([]), String::new()));
}

/// The app takes its time as soon as there is something to send, and whoever decides is quick and impatient.
#[tokio::test(start_paused = true)]
async fn a_slow_phone_does_not_send_twice() {
    struct Slows<'a>(&'a FakePhone, u64);
    impl Company for Slows<'_> {
        fn before(&self, number: u32) -> bool {
            // The fourth step is the tap on "Send".
            if number == 4 {
                self.0.pace(Pace { lag: Duration::from_millis(self.1), ..Pace::default() });
            }
            false
        }
    }
    for lag in [600, 1_500, 2_500] {
        let phone = FakePhone::default();
        let mut answers = weekend();
        answers.insert(4, tap("\"Send\""));
        answers.insert(4, tap("\"Send\""));
        let (guard, models) = (guard(&phone).await, models(&script(answers)));
        let company = Slows(&phone, lag);
        let report = run(may_send(WEEKEND, None), &phone, &models, &guard, &company, &Stop::default()).await;
        assert_eq!(sent(&phone, "Robin"), json!([EXACTLY]), "{lag} ms: {:?}", what(&report));
    }
}

#[tokio::test(start_paused = true)]
async fn a_route_does_not_say_that_a_message_has_gone_if_it_has_not() {
    let route = weekend_route().await;
    let phone = FakePhone::default();
    // The fourth gesture is the tap on "Send".
    phone.trouble(Trouble { lose_at: Some(4), ..Trouble::default() });
    let report = fly(&phone, may_send(WEEKEND, Some(route)), &Models::default()).await;
    is_done(&report);
    assert_eq!(sent(&phone, "Robin"), json!([EXACTLY]), "{:?}", what(&report));
}

/// The messenger that Android brings along: a picture says nothing about itself, and is a face until something is written.
fn plain_messenger() -> FakePhone {
    let phone = FakePhone::default();
    phone.trouble(Trouble { wordless_send: true, enter_breaks: true, ..Trouble::default() });
    phone
}

fn weekend_in_the_plain_messenger() -> Vec<Value> {
    let write = json!([{ "act": "write", "on": "Send message", "text": EXACTLY, "enter": true }]);
    vec![chatter(), tap("Robin"), write, tap("beside your text"), done("Robin has the message.")]
}

#[tokio::test(start_paused = true)]
async fn a_message_goes_out_by_a_picture_without_a_word() {
    let phone = plain_messenger();
    let yes = Listener { says_yes: true, ..Listener::default() };
    let answers = script(weekend_in_the_plain_messenger());
    let report = fly_with(&phone, job(WEEKEND), &models(&answers), &yes).await;
    is_done(&report);
    assert_eq!((sent(&phone, "Robin"), draft(&phone, "Robin")), (json!([EXACTLY]), String::new()));
    assert_eq!(*yes.questions.lock().unwrap(), ["Send “Have a nice weekend!” in Chatter (Robin)"]);
    let route = learned(&report);

    let phone = plain_messenger();
    is_done(&fly(&phone, may_send(WEEKEND, Some(route)), &Models::default()).await);
    assert_eq!((sent(&phone, "Robin"), draft(&phone, "Robin")), (json!([EXACTLY]), String::new()));
}

#[tokio::test(start_paused = true)]
async fn a_picture_without_a_word_does_not_send_without_a_yes() {
    let phone = plain_messenger();
    let no = Listener::default();
    let mut answers = weekend_in_the_plain_messenger();
    // This one does not use the enter key, so the picture is the first that could send.
    answers[2] = json!([{ "act": "write", "on": "Send message", "text": EXACTLY }]);
    let report = fly_with(&phone, job(WEEKEND), &models(&script(answers)), &no).await;
    assert!(matches!(report.outcome, Outcome::Declined(_)), "{:?}", report.outcome);
    assert_eq!((sent(&phone, "Robin"), draft(&phone, "Robin")), (json!([]), String::new()));
}

#[tokio::test(start_paused = true)]
async fn words_that_were_left_there_with_a_new_line_are_sent_without_it() {
    let phone = plain_messenger();
    owner_writes(&phone, "Robin", "Have a nice weekend!\n").await;
    let model = script([tap("beside your text"), done("Robin has the message.")]);
    let report = fly(&phone, may_send(WEEKEND, None), &models(&model)).await;
    is_done(&report);
    assert_eq!(sent(&phone, "Robin"), json!([EXACTLY]));
    // The face of somebody is not the arrow: with nothing written, nothing is asked and nothing goes out.
    let phone = plain_messenger();
    let look =
        script([chatter(), tap("Robin"), tap("button ("), done("Seen."), done("Seen."), done("Seen.")]);
    let listener = Listener::default();
    fly_with(&phone, job("Look at the chat with Robin in Chatter"), &models(&look), &listener).await;
    assert_eq!((listener.questions.lock().unwrap().len(), sent(&phone, "Robin")), (0, json!([])));
}
