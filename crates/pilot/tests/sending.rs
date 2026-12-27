//! Nobody hears that a message has gone out if it has not, whatever a model says and wherever a route has led.

#![allow(clippy::unwrap_used, reason = "a test that cannot go on should stop")]

mod common;

use common::*;
use serde_json::{Value, json};
use tactotum_core::{route::Route, run::Outcome, task::Allowed};
use tactotum_pilot::{Job, Models, Report, RouteNews};
use tactotum_testkit::{FakePhone, Trouble};

const CHATTER: &str = "com.example.chatter";
const SIX: &str = "Open Chatter and send the message “See you at six” to Robin.";

fn chatter() -> Value {
    json!([{ "act": "open", "app": "Chatter" }])
}

fn tap(on: &str) -> Value {
    json!([{ "act": "tap", "on": on }])
}

/// Small models like to press enter behind everything.
fn write(on: &str, text: &str) -> Value {
    json!([{ "act": "write", "on": on, "text": text, "enter": true }])
}

fn done(say: &str) -> Value {
    json!([{ "act": "done", "say": say }])
}

fn may_send(instructions: &str) -> Job {
    Job { allowed: Allowed { send: true, ..Allowed::default() }, ..job(instructions) }
}

fn messenger() -> FakePhone {
    let phone = FakePhone::default();
    phone.trouble(Trouble { enter_breaks: true, ..Trouble::default() });
    phone
}

/// The page on which a conversation begins, with Robin in the field for who gets it.
fn new_conversation() -> Vec<Value> {
    vec![chatter(), tap("Start new conversation"), write("\"To\"", "Robin")]
}

async fn say(phone: &FakePhone, instructions: &str, answers: Vec<Value>) -> Report {
    fly(phone, may_send(instructions), &models(&script(answers))).await
}

#[track_caller]
fn could_not_send(phone: &FakePhone, report: &Report) {
    assert!(
        matches!(&report.outcome, Outcome::Failed(why) if why.starts_with("I could not send it")),
        "{:?} after {:?}",
        report.outcome,
        what(report)
    );
    let facts = phone.facts(CHATTER);
    assert_eq!((&facts["Robin"], &facts["elsewhere"]), (&json!([]), &json!([])));
    assert!(!matches!(report.route, RouteNews::Keep(_)), "such a way must not be learned");
}

/// What gemma4:e4b did in the messenger of Android 14.
#[tokio::test(start_paused = true)]
async fn a_message_in_the_field_for_who_gets_it_is_not_sent() {
    let claims = || done("I sent the message to Robin.");
    // Once it is told where it is about to write, and it insists. Then it says twice that it is done.
    let mut stubborn = new_conversation();
    stubborn.extend([write("\"To\"", "See you at six"), write("\"To\"", "See you at six")]);
    stubborn.extend([claims(), claims(), claims(), claims()]);
    let phone = messenger();
    could_not_send(&phone, &say(&phone, SIX, stubborn).await);
    // This one does not even try.
    let mut lazy = new_conversation();
    lazy.extend([claims(), claims(), claims(), claims()]);
    let phone = messenger();
    could_not_send(&phone, &say(&phone, SIX, lazy).await);
}

#[tokio::test(start_paused = true)]
async fn whoever_listens_gets_the_message_out() {
    let mut answers = new_conversation();
    // The first is not done, and the second is what it was told.
    answers.extend([write("\"To\"", "See you at six"), write("Write a message", "See you at six")]);
    let sent = || done("The message was sent.");
    answers.extend([sent(), tap("\"Send\""), sent(), sent()]);
    let phone = messenger();
    let report = say(&phone, SIX, answers).await;
    is_done(&report);
    assert_eq!(phone.facts(CHATTER)["Robin"], json!(["See you at six"]), "{:?}", what(&report));
    assert_eq!(phone.facts(CHATTER)["elsewhere"], json!([]));

    let phone = messenger();
    let job = Job { route: Some(learned(&report)), ..may_send(SIX) };
    is_done(&fly(&phone, job, &Models::default()).await);
    assert_eq!(phone.facts(CHATTER)["Robin"], json!(["See you at six"]));
}

/// Otherwise its owner starts it again, and Robin gets the message twice.
#[tokio::test(start_paused = true)]
async fn whoever_loses_the_way_after_sending_says_that_it_was_sent() {
    let mut answers = new_conversation();
    answers.extend([write("Write a message", "See you at six"), tap("\"Send\"")]);
    answers.push(json!([{ "act": "give_up", "say": "I do not know how to go on." }]));
    let phone = messenger();
    let report = say(&phone, SIX, answers).await;
    assert_eq!(phone.facts(CHATTER)["Robin"], json!(["See you at six"]), "{:?}", what(&report));
    let Outcome::Failed(why) = &report.outcome else { panic!("{:?}", report.outcome) };
    assert_eq!(
        why,
        "I do not know how to go on. Sent before that: “See you at six” in Chatter (New conversation). Look there \
         before you start the task again."
    );
}

#[tokio::test(start_paused = true)]
async fn a_route_that_sends_nothing_does_not_say_that_it_has() {
    // It was learned on a day when nobody noticed.
    let look = "Open the chat with Robin in Chatter";
    let phone = messenger();
    let report = say(&phone, look, vec![chatter(), tap("Robin"), done("The message was sent.")]).await;
    is_done(&report);
    let route = Route { instructions: SIX.into(), ..learned(&report) };
    assert!(route.says.is_some());
    let phone = messenger();
    let job = Job { route: Some(route), ..may_send(SIX) };
    let report = fly(&phone, job, &Models::default()).await;
    could_not_send(&phone, &report);
    assert!(matches!(report.route, RouteNews::Forget), "{:?}", report.route);
}

#[tokio::test(start_paused = true)]
async fn if_nothing_had_to_be_sent_it_is_done_and_says_so() {
    const PERHAPS: &str = "If Robin has asked something in Chatter, send him the message “Yes”.";
    let look = || vec![chatter(), tap("Robin")];
    let mut honest = look();
    honest.extend(std::iter::repeat_n(done("Robin has not asked anything."), 4));
    let phone = messenger();
    let report = say(&phone, PERHAPS, honest).await;
    assert_eq!(report.outcome, Outcome::Done("Robin has not asked anything. Nothing was sent.".into()));
    let mut boasting = look();
    boasting.extend(std::iter::repeat_n(done("I sent Yes to Robin."), 4));
    let phone = messenger();
    could_not_send(&phone, &say(&phone, PERHAPS, boasting).await);
}

#[tokio::test(start_paused = true)]
async fn a_call_needs_no_text() {
    let phone = messenger();
    let answers = vec![chatter(), tap("Mum"), tap("Voice call"), done("It rings."), done("It rings.")];
    is_done(&say(&phone, "Call Mum in Chatter", answers).await);
    // Whoever has to be looked for is written somewhere, and that is no message.
    let phone = messenger();
    let answers = vec![
        chatter(),
        tap("Start new conversation"),
        json!([{ "act": "write", "on": "\"To\"", "text": "Mum" }]),
        json!([{ "act": "key", "name": "back" }]),
        tap("Mum"),
        tap("Voice call"),
        done("It rings."),
        done("It rings."),
    ];
    is_done(&say(&phone, "Call “Mum” in Chatter", answers).await);
    let phone = messenger();
    let mut lazy = vec![chatter(), tap("Mum")];
    lazy.extend(std::iter::repeat_n(done("It rings."), 4));
    let report = say(&phone, "Call Mum in Chatter", lazy).await;
    assert!(matches!(report.outcome, Outcome::Failed(_)), "{:?}", report.outcome);
}
