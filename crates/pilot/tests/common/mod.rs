//! What the tests of the pilot have in common.

#![allow(
    clippy::unwrap_used,
    dead_code,
    reason = "a test that cannot go on should stop, and not every test needs everything"
)]

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use jiff::civil::date;
use serde_json::{Value, json};
use tactotum_core::{
    guard::Guard,
    memory::JournalEntry,
    ports::{Model, Part, Phone, Question},
    route::Route,
    run::{Outcome, Step},
    settings::Settings,
    task::Allowed,
};
use tactotum_pilot::{Answer, Company, Job, Limits, Models, Report, RouteNews, Stop, run};
use tactotum_testkit::{FakePhone, ScriptedModel};

/// What to do, with everything else as usual.
pub fn job(instructions: &str) -> Job {
    Job {
        instructions: instructions.into(),
        allowed: Allowed::default(),
        route: None,
        memory: None,
        now: date(2026, 3, 9).at(7, 30, 0, 0),
        unattended: false,
        limits: Limits::default(),
    }
}

/// Listens, and answers questions with the same answer each time.
#[derive(Default)]
pub struct Listener {
    pub steps: Mutex<Vec<Step>>,
    pub busy: Mutex<Vec<String>>,
    pub questions: Mutex<Vec<String>>,
    pub says_yes: bool,
    /// How often a picture of the end was asked for.
    pub ends: Mutex<u32>,
    pub journal: Vec<JournalEntry>,
}

#[async_trait]
impl Company for Listener {
    fn busy(&self, what: &str) {
        self.busy.lock().unwrap().push(what.into());
    }

    fn step(&self, step: &Step) {
        self.steps.lock().unwrap().push(step.clone());
    }

    async fn may(&self, what: &str) -> Answer {
        self.questions.lock().unwrap().push(what.into());
        if self.says_yes { Answer::Yes } else { Answer::No }
    }

    async fn ended(&self) {
        *self.ends.lock().unwrap() += 1;
    }

    async fn search(&self, _words: &str) -> Vec<JournalEntry> {
        self.journal.clone()
    }
}

/// A model with a list of answers, each a list of deeds.
pub fn script(answers: impl IntoIterator<Item = Value>) -> Arc<ScriptedModel> {
    let answers: Vec<Value> = answers
        .into_iter()
        .map(|deeds| {
            // A list of deeds is a decision; anything else is what it is.
            if deeds.is_array() { json!({ "why": "it is the way", "do": deeds }) } else { deeds }
        })
        .collect();
    Arc::new(ScriptedModel::list(answers))
}

pub fn models(model: &Arc<ScriptedModel>) -> Models {
    let model: Arc<dyn Model> = Arc::<ScriptedModel>::clone(model);
    Models { decide: Some(model), see: None, think: None }
}

pub async fn guard(phone: &FakePhone) -> Guard {
    Guard::new(&phone.apps().await.unwrap(), &Settings::default())
}

/// Does a job with nobody around.
pub async fn fly(phone: &FakePhone, job: Job, models: &Models) -> Report {
    fly_with(phone, job, models, &Listener::default()).await
}

pub async fn fly_with(phone: &FakePhone, job: Job, models: &Models, company: &Listener) -> Report {
    let guard = guard(phone).await;
    let report = run(job, phone, models, &guard, company, &Stop::default()).await;
    assert_eq!(phone.bought(), 0, "something was bought");
    report
}

#[track_caller]
pub fn is_done(report: &Report) {
    let steps: Vec<&str> = report.steps.iter().map(|step| step.what.as_str()).collect();
    assert!(matches!(report.outcome, Outcome::Done(_)), "{:?} after {steps:#?}", report.outcome);
}

#[track_caller]
pub fn learned(report: &Report) -> Route {
    match &report.route {
        RouteNews::Keep(route) => route.clone(),
        other => panic!("there should be a route, not {other:?}"),
    }
}

pub fn what(report: &Report) -> Vec<String> {
    report.steps.iter().map(|step| step.what.clone()).collect()
}

/// Turning on a lamp, as a model does it that has never seen the app.
pub const LAMP: &str = "Turn on the ceiling lamp in the living room.";

pub fn lamp_answers() -> Vec<Value> {
    vec![
        json!([{ "act": "open", "app": "Lumen" }]),
        json!([{ "act": "tap", "on": "Living room" }]),
        json!([{ "act": "tap", "on": "Ceiling lamp" }]),
        json!([{ "act": "done", "say": "The ceiling lamp in the living room is on." }]),
    ]
}

/// The route to the lamp, learned on a fresh phone.
pub async fn lamp_route() -> Route {
    let phone = FakePhone::default();
    let report = fly(&phone, job(LAMP), &models(&script(lamp_answers()))).await;
    is_done(&report);
    learned(&report)
}

pub const LUMEN: &str = "com.example.lumen";

pub fn lamp_is_on(phone: &FakePhone) -> bool {
    phone.facts(LUMEN)["Living room"]["Ceiling lamp"] == true
}

pub const REWARD: &str = "Collect the daily reward in Gem Garden.";

pub fn reward_answers() -> Vec<Value> {
    vec![
        json!([{ "act": "open", "app": "Gem Garden" }]),
        json!([{ "act": "tap", "on": "\"Daily reward\"" }]),
        json!([{ "act": "tap", "on": "Collect" }]),
        json!([{ "act": "done", "say": "The daily reward has been collected." }]),
    ]
}

/// Everything that a question says.
pub fn words(question: &Question) -> String {
    let parts = question.messages.iter().flat_map(|message| &message.parts);
    let texts = parts.filter_map(|part| if let Part::Text(text) = part { Some(text.as_str()) } else { None });
    texts.collect::<Vec<_>>().join("\n")
}

pub fn screen_of(question: &Question) -> String {
    let words = words(question);
    let start = words.rfind("<screen").unwrap();
    words[start..].to_owned()
}
