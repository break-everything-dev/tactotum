//! What a run leaves behind for the next one: a journal, a notebook, and nothing at all if nobody wants it.

#![allow(clippy::unwrap_used, reason = "a test that cannot go on should stop")]

mod common;

use common::*;
use serde_json::{Value, json};
use tactotum_core::{
    memory::{JournalEntry, Notebook},
    ports::{Part, Question},
    run::{Outcome, RunId},
};
use tactotum_pilot::{Job, Models, Remembered};
use tactotum_testkit::FakePhone;

const PAGE: &str = "# Gem Garden\n- Level 12 reached\n- The gem goes round: left, middle, right\n- Plan: play one level each \
                    morning, keep three energy for Sunday";

fn words(question: &Question) -> String {
    let parts = question.messages.iter().flat_map(|message| &message.parts);
    let texts = parts.filter_map(|part| if let Part::Text(text) = part { Some(text.as_str()) } else { None });
    texts.collect::<Vec<_>>().join("\n")
}

fn remembering(page: &str) -> Job {
    let notebook = Notebook { name: "garden".into(), text: page.into() };
    let journal = vec![JournalEntry {
        run: RunId("7".into()),
        at: "2026-03-08T07:00:00Z".parse().unwrap(),
        text: "Played level 11 and won.".into(),
    }];
    Job {
        memory: Some(Remembered { notebook, journal }),
        ..job("Look after the garden in Gem Garden: collect the daily reward.")
    }
}

fn answers(notes: impl IntoIterator<Item = Value>) -> Vec<Value> {
    let mut answers = vec![
        json!([{ "act": "open", "app": "Gem Garden" }]),
        json!([{ "act": "tap", "on": "\"Daily reward\"" }]),
        json!([{ "act": "tap", "on": "Collect" }]),
        json!([{ "act": "done", "say": "The reward has been collected." }]),
    ];
    answers.extend(notes);
    answers
}

#[tokio::test(start_paused = true)]
async fn the_notebook_is_read_whole_and_written_anew() {
    let phone = FakePhone::default();
    let new = PAGE.replace("- Plan", "- 390 coins\n- Plan");
    let model =
        script(answers([json!({ "journal": "Collected 50 coins; there are 390 now.", "notebook": new })]));
    let report = fly(&phone, remembering(PAGE), &models(&model)).await;
    is_done(&report);
    assert_eq!(report.notebook, Some(new));
    assert_eq!(report.journal.as_deref(), Some("Collected 50 coins; there are 390 now."));
    let asked = model.asked();
    let first = words(&asked[0]);
    assert!(first.contains("The gem goes round: left, middle, right"), "{first}");
    assert!(first.contains("2026-03-08: Played level 11 and won."), "{first}");
    let last = words(asked.last().unwrap());
    assert!(last.contains("3. Tap “Collect”") && last.contains("390 coins"), "{last}");
}

#[tokio::test(start_paused = true)]
async fn a_page_that_would_lose_everything_is_refused() {
    let phone = FakePhone::default();
    let bad = || json!({ "journal": "Collected the reward.", "notebook": "All done." });
    let model = script(answers([bad(), bad()]));
    let report = fly(&phone, remembering(PAGE), &models(&model)).await;
    is_done(&report);
    assert_eq!(report.notebook, None, "the old page stays");
    assert_eq!(report.journal.as_deref(), Some("Collected the reward."));
    assert!(words(model.asked().last().unwrap()).contains("Most of the old page is lost"));
}

#[tokio::test(start_paused = true)]
async fn a_second_attempt_may_be_better() {
    let phone = FakePhone::default();
    let good = PAGE.replace("Level 12", "Level 13");
    let model = script(answers([
        json!({ "journal": "Collected.", "notebook": "" }),
        json!({ "journal": "Collected.", "notebook": good }),
    ]));
    let report = fly(&phone, remembering(PAGE), &models(&model)).await;
    assert_eq!(report.notebook, Some(good));
}

#[tokio::test(start_paused = true)]
async fn a_model_that_cannot_write_does_not_undo_what_was_done() {
    let phone = FakePhone::default();
    let report = fly(&phone, remembering(PAGE), &models(&script(answers([])))).await;
    is_done(&report);
    assert_eq!(report.notebook, None);
    assert_eq!(report.journal.as_deref(), Some("The reward has been collected."));
}

#[tokio::test(start_paused = true)]
async fn what_went_wrong_is_in_the_journal_without_asking_anybody() {
    let phone = FakePhone::default();
    let model = script([json!([{ "act": "give_up", "say": "There is no garden" }])]);
    let report = fly(&phone, remembering(PAGE), &models(&model)).await;
    assert_eq!(report.outcome, Outcome::Failed("There is no garden.".into()));
    assert_eq!(report.journal.as_deref(), Some("It could not be done: There is no garden."));
    assert_eq!((report.notebook, report.effort.questions), (None, 1));
}

#[tokio::test(start_paused = true)]
async fn a_known_route_with_a_memory_only_asks_for_the_notes() {
    let phone = FakePhone::default();
    let notes = json!({ "journal": "Collected.", "notebook": PAGE });
    let first = fly(&phone, remembering(PAGE), &models(&script(answers([notes.clone()])))).await;
    phone.new_day();
    let job = Job { route: Some(learned(&first)), ..remembering(PAGE) };
    let second = fly(&phone, job, &models(&script([notes]))).await;
    is_done(&second);
    assert_eq!((second.effort.questions, second.effort.steps_known), (1, 3));
    assert_eq!(second.notebook, None, "nothing has changed on the page");
}

#[tokio::test(start_paused = true)]
async fn a_task_without_memory_costs_nothing_extra() {
    let phone = FakePhone::default();
    let model = script(lamp_answers());
    let report = fly(&phone, job(LAMP), &models(&model)).await;
    assert_eq!((report.notebook, report.journal, report.effort.questions), (None, None, 4));
    let asked = words(&model.asked()[0]);
    assert!(!asked.contains("notebook") && !asked.contains("journal"), "{asked}");
}

#[tokio::test(start_paused = true)]
async fn somebody_cleverer_writes_the_notes_if_there_is_one() {
    let phone = FakePhone::default();
    let clever = script([json!({ "journal": "Collected.", "notebook": PAGE })]);
    let quick = script(answers([]));
    let models = Models { think: Some(clever.clone()), ..models(&quick) };
    is_done(&fly(&phone, remembering(PAGE), &models).await);
    assert_eq!((clever.asked().len(), quick.asked().len()), (1, 4));
}
