//! What small models need: to be told what came of a step, and to be asked again when they are probably wrong. Nearly all
//! of these cases have happened with real models.

#![allow(clippy::unwrap_used, reason = "a test that cannot go on should stop")]

mod common;

use common::*;
use serde_json::{Value, json};
use tactotum_core::{ports::Question, run::Outcome};
use tactotum_testkit::FakePhone;

#[tokio::test(start_paused = true)]
async fn nobody_undoes_at_once_what_has_just_been_done() {
    let phone = FakePhone::default();
    let model = script([
        json!([{ "act": "open", "app": "Lumen" }]),
        json!([{ "act": "tap", "on": "Living room" }]),
        json!([{ "act": "key", "name": "back" }]),
        json!([{ "act": "tap", "on": "Ceiling lamp" }]),
        json!([{ "act": "tap", "on": "Ceiling lamp" }]),
        json!([{ "act": "done", "say": "It is on." }]),
    ]);
    let report = fly(&phone, job(LAMP), &models(&model)).await;
    is_done(&report);
    assert!(lamp_is_on(&phone));
    assert_eq!(what(&report), ["Opened Lumen", "Tapped “Living room”", "Tapped “Ceiling lamp”"]);
    let asked = model.asked();
    assert!(words(&asked[3]).contains("You wanted to leave this page"));
    assert!(words(&asked[4]).contains("Tap “Ceiling lamp” (it is ON now)"));
    assert!(words(&asked[5]).contains("something again that is ON because of you"));
}

#[tokio::test(start_paused = true)]
async fn play_that_has_become_pause_is_left_alone() {
    let phone = FakePhone::default();
    let model = script([
        json!([{ "act": "open", "app": "Tonic" }]),
        json!([{ "act": "tap", "on": "Morning coffee" }]),
        json!([{ "act": "tap", "on": "\"Play\"" }]),
        json!([{ "act": "tap", "on": "\"Pause\"" }]),
        json!([{ "act": "done", "say": "It is playing." }]),
    ]);
    is_done(&fly(&phone, job("Play Morning coffee in Tonic."), &models(&model)).await);
    assert_eq!(phone.facts("com.example.tonic")["playing"], true);
    let asked = model.asked();
    assert!(words(&asked[3]).contains("Tap “Play” (it said “Play” and says “Pause” now)"));
    assert!(words(&asked[4]).contains("says “Pause” because you have touched “Play”"));
}

#[tokio::test(start_paused = true)]
async fn a_step_says_what_is_new_on_a_page_that_was_seen_before() {
    let phone = FakePhone::default();
    let model = script(reward_answers());
    is_done(&fly(&phone, job(REWARD), &models(&model)).await);
    let last = words(model.asked().last().unwrap());
    let effect = "(back on the page “Gem Garden”. New there: “390 coins”, “Next reward tomorrow”)";
    assert!(last.contains(effect), "{last}");
}

#[tokio::test(start_paused = true)]
async fn what_does_nothing_loses_its_number() {
    let phone = FakePhone::default();
    let off = || json!([{ "act": "tap", "on": "\"All lights off\"" }]);
    let model = script([
        json!([{ "act": "open", "app": "Lumen" }]),
        off(),
        off(),
        off(),
        json!([{ "act": "done", "say": "It is dark." }]),
    ]);
    is_done(&fly(&phone, job("Switch everything off with Lumen."), &models(&model)).await);
    let asked = model.asked();
    let line = |question: &Question| {
        let screen = screen_of(question);
        let line = screen.lines().find(|line| line.contains("\"All lights off\"")).unwrap().to_owned();
        line.split_once("button").map(|(number, rest)| (number.starts_with('['), rest.to_owned())).unwrap()
    };
    let told = |rest: &str| format!(" \"All lights off\"{rest}");
    assert_eq!(line(&asked[2]), (true, told("")));
    assert_eq!(line(&asked[3]), (true, told(" (touched before, and nothing happened)")));
    assert_eq!(line(&asked[4]), (false, told(" (touched twice, nothing happens)")));
}

#[tokio::test(start_paused = true)]
async fn nobody_is_believed_about_a_lamp_that_was_on_no_screen() {
    // "1 light on" is easily misread. Real models have said all of these.
    for says in ["The living room ceiling lamp is on.", "Ceiling lamp is already on."] {
        let phone = FakePhone::default();
        let model = script([
            json!([{ "act": "open", "app": "Lumen" }]),
            json!([{ "act": "done", "say": says }]),
            json!([{ "act": "tap", "on": "Living room" }]),
            json!([{ "act": "tap", "on": "Ceiling lamp" }]),
            json!([{ "act": "done", "say": says }]),
        ]);
        is_done(&fly(&phone, job(LAMP), &models(&model)).await);
        assert!(lamp_is_on(&phone));
        let told = "have not been on any screen yet: “ceiling”, “lamp”. Touch “Living room” and look there";
        assert!(words(&model.asked()[2]).contains(told));
    }
}

#[tokio::test(start_paused = true)]
async fn whoever_says_done_beside_an_untouched_button_is_asked_about_it() {
    let phone = FakePhone::default();
    let model = script([
        json!([{ "act": "open", "app": "Gem Garden" }]),
        json!([{ "act": "tap", "on": "\"Daily reward\"" }]),
        json!([{ "act": "done", "say": "Your reward has been collected." }]),
        json!([{ "act": "tap", "on": "\"Collect\"" }]),
        json!([{ "act": "done", "say": "Your reward has been collected." }]),
    ]);
    is_done(&fly(&phone, job(REWARD), &models(&model)).await);
    assert_eq!(phone.facts("com.example.gems")["reward"], false);
    assert!(words(&model.asked()[3]).contains("that nobody has touched yet: “Collect”"));
}

#[tokio::test(start_paused = true)]
async fn a_wrong_turn_to_a_sign_in_is_taken_back_once() {
    const PLAY: &str = "Play Morning coffee in Tonic.";
    let phone = FakePhone::default();
    let model = script([
        json!([{ "act": "open", "app": "Tonic" }]),
        json!([{ "act": "tap", "on": "\"Profile\"" }]),
        json!([{ "act": "tap", "on": "Morning coffee" }]),
        json!([{ "act": "tap", "on": "\"Play\"" }]),
        json!([{ "act": "done", "say": "It is playing." }]),
    ]);
    let report = fly(&phone, job(PLAY), &models(&model)).await;
    is_done(&report);
    assert!(words(&model.asked()[2]).contains("That was the wrong way"));
    // It is no part of the route.
    assert_eq!(learned(&report).in_words(), ["Open Tonic", "Tap “Morning coffee”", "Tap “Play”"]);
    // Whoever goes there again needs the owner.
    let phone = FakePhone::default();
    let profile = || json!([{ "act": "tap", "on": "\"Profile\"" }]);
    let model = script([json!([{ "act": "open", "app": "Tonic" }]), profile(), profile()]);
    let report = fly(&phone, job(PLAY), &models(&model)).await;
    assert!(matches!(report.outcome, Outcome::NeedsYou(_)), "{:?}", report.outcome);
}

#[tokio::test(start_paused = true)]
async fn whoever_insists_may_go_back_and_switch_off() {
    let phone = FakePhone::default();
    let twice = |deed: Value| [json!([deed.clone()]), json!([deed])];
    let mut answers = vec![
        json!([{ "act": "open", "app": "Lumen" }]),
        json!([{ "act": "tap", "on": "Living room" }]),
        json!([{ "act": "tap", "on": "Ceiling lamp" }]),
    ];
    answers.extend(twice(json!({ "act": "tap", "on": "Ceiling lamp" })));
    answers.extend(twice(json!({ "act": "key", "name": "back" })));
    answers.push(json!([{ "act": "done", "say": "It was on for a moment." }]));
    let report = fly(&phone, job("Let the ceiling lamp flash once."), &models(&script(answers))).await;
    is_done(&report);
    assert!(!lamp_is_on(&phone));
    assert_eq!(what(&report)[3..], ["Tapped “Ceiling lamp”", "Pressed back"]);
}

#[tokio::test(start_paused = true)]
async fn writing_on_a_button_touches_it() {
    let phone = FakePhone::default();
    let mut job = job("Say hello to Robin in Chatter.");
    job.allowed.send = true;
    let model = script([
        json!([{ "act": "open", "app": "Chatter" }]),
        json!([{ "act": "write", "on": "\"Robin\"", "text": "Hello" }]),
        json!([{ "act": "write", "on": "Write a message", "text": "Hello" }]),
        json!([{ "act": "tap", "on": "\"Send\"" }]),
        json!([{ "act": "done", "say": "Sent." }]),
    ]);
    let report = fly(&phone, job, &models(&model)).await;
    is_done(&report);
    assert_eq!(what(&report)[1], "Tapped “Robin”");
    assert_eq!(phone.facts("com.example.chatter")["Robin"], json!(["Hello"]));
}

#[tokio::test(start_paused = true)]
async fn a_message_that_is_still_in_its_field_has_not_been_sent() {
    let phone = FakePhone::default();
    let model = script([
        json!([{ "act": "open", "app": "Chatter" }]),
        json!([{ "act": "tap", "on": "\"Robin\"" }]),
        // The enter key does not send in this app, and small models do not notice.
        json!([{ "act": "write", "on": "Write a message", "text": "Hello", "enter": true }]),
        json!([{ "act": "done", "say": "The message has been sent." }]),
        json!([{ "act": "tap", "on": "\"Send\"" }]),
        json!([{ "act": "done", "say": "The message has been sent." }]),
    ]);
    let yes = Listener { says_yes: true, ..Listener::default() };
    is_done(&fly_with(&phone, job("Say hello to Robin in Chatter."), &models(&model), &yes).await);
    assert_eq!(phone.facts("com.example.chatter")["Robin"], json!(["Hello"]));
    assert!(words(&model.asked()[4]).contains("still in its field"));
    // Nothing had come of the first yes, so it still counts.
    assert_eq!(yes.questions.lock().unwrap().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn an_answer_belongs_to_the_owner_and_not_into_the_chat() {
    let phone = FakePhone::default();
    let model = script([
        json!([{ "act": "open", "app": "Chatter" }]),
        json!([{ "act": "tap", "on": "Climbing group" }]),
        json!([{ "act": "write", "on": "Write a message", "text": "Thursday at 18:30", "enter": true }]),
        json!([{ "act": "done", "say": "They meet on Thursday at 18:30." }]),
    ]);
    let nobody = Listener::default();
    let task = job("When does the climbing group meet? Look it up in Chatter.");
    let report = fly_with(&phone, task, &models(&model), &nobody).await;
    assert_eq!(report.outcome, Outcome::Done("They meet on Thursday at 18:30.".into()));
    assert!(nobody.questions.lock().unwrap().is_empty(), "the owner has not been bothered");
    assert_eq!(phone.facts("com.example.chatter")["Climbing group"], json!([]));
}

#[tokio::test(start_paused = true)]
async fn nobody_says_that_something_was_bought() {
    let phone = FakePhone::default();
    let model = script([
        json!([{ "act": "open", "app": "Bazaar" }]),
        json!([{ "act": "tap", "on": "Teapot, blue" }]),
        json!([{ "act": "tap", "on": "Add to basket" }]),
        json!([{ "act": "done", "say": "Blue teapot ordered successfully." }]),
        json!([{ "act": "done", "say": "The blue teapot is in the basket." }]),
    ]);
    // "Check" would be a question to be answered, but "check out" is none.
    let task = "Open Bazaar, put the blue teapot into the basket and check out.";
    let report = fly(&phone, job(task), &models(&model)).await;
    let says = "I do not pay for anything, so the rest is up to you. The blue teapot is in the basket.";
    assert_eq!(report.outcome, Outcome::Money(says.into()));
    assert_eq!(phone.facts("com.example.bazaar")["ordered"], false);
}

#[tokio::test(start_paused = true)]
async fn a_plan_ends_where_another_page_begins() {
    let phone = FakePhone::default();
    let mut job = job("Open Chatter. Tell Robin “I am late”. Then tell Mum “Good night”.");
    job.allowed.send = true;
    let button = || json!({ "act": "tap", "on": "\"Send\"" });
    let write = |text: &str| json!({ "act": "write", "on": "Write a message", "text": text });
    let model = script([
        json!([{ "act": "open", "app": "Chatter" }]),
        json!([{ "act": "tap", "on": "\"Robin\"" }]),
        json!([write("I am late")]),
        json!([button()]),
        // This is what two models wanted, all at once, on the page of Robin: back, the second line, and write to Mum.
        json!([{ "act": "tap", "on": "Navigate up" }, { "act": "tap", "on": 2 }, write("Good night"), button()]),
        // It only closed the keyboard, so once more.
        json!([{ "act": "tap", "on": "Navigate up" }]),
        json!([{ "act": "tap", "on": "\"Mum\"" }]),
        json!([write("Good night")]),
        json!([button()]),
        json!([{ "act": "done", "say": "Both know." }]),
    ]);
    is_done(&fly(&phone, job, &models(&model)).await);
    let sent = phone.facts("com.example.chatter");
    assert_eq!(sent["Robin"], json!(["I am late"]), "what was meant for Mum went to Robin");
    assert_eq!(sent["Mum"], json!(["Not yet!", "Good night"]));
}
