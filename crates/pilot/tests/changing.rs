//! The screen changes while somebody thinks. What was decided is judged by the screen as it is then.

#![allow(clippy::unwrap_used, reason = "a test that cannot go on should stop")]

mod common;

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use async_trait::async_trait;
use common::*;
use serde_json::json;
use tactotum_core::{
    guard::Cleared,
    memory::JournalEntry,
    phone::{App, Presence},
    ports::{Phone, PhoneError, Settled},
    run::{Outcome, Step},
    screen::{Node, NodeId, Picture, Rect, Screen},
};
use tactotum_pilot::{Answer, Company, Models, Report, Stop, run};
use tactotum_testkit::{FakePhone, ScriptedModel};

/// A phone on which a price comes up in the same window, as on a page that loads bit by bit.
struct Late {
    phone: FakePhone,
    price: Arc<AtomicBool>,
}

#[async_trait]
impl Phone for Late {
    async fn look(&self) -> Result<Screen, PhoneError> {
        let mut screen = self.phone.look().await?;
        if self.price.load(Ordering::Relaxed) {
            screen.nodes.push(Node {
                parent: Some(NodeId(0)),
                class: "TextView".into(),
                text: "£9.99 a month".into(),
                bounds: Rect { left: 0, top: 200, right: 900, bottom: 260 },
                ..Node::default()
            });
        }
        Ok(screen)
    }

    async fn picture(&self, longest: u32) -> Result<Picture, PhoneError> {
        self.phone.picture(longest).await
    }

    async fn act(&self, intent: &Cleared) -> Result<(), PhoneError> {
        self.phone.act(intent).await
    }

    async fn settle(&self, quiet: Duration, limit: Duration) -> Result<Settled, PhoneError> {
        self.phone.settle(quiet, limit).await
    }

    async fn apps(&self) -> Result<Vec<App>, PhoneError> {
        self.phone.apps().await
    }

    async fn presence(&self) -> Result<Presence, PhoneError> {
        self.phone.presence().await
    }
}

/// Says yes, and meanwhile a price comes up.
struct SlowOwner(Arc<AtomicBool>);

#[async_trait]
impl Company for SlowOwner {
    fn busy(&self, _what: &str) {}

    fn step(&self, _step: &Step) {}

    async fn may(&self, _what: &str) -> Answer {
        self.0.store(true, Ordering::Relaxed);
        Answer::Yes
    }

    async fn search(&self, _words: &str) -> Vec<JournalEntry> {
        Vec::new()
    }
}

async fn fly_late(late: &Late, task: &str, model: &Arc<ScriptedModel>, owner: &dyn Company) -> Report {
    let guard = guard(&late.phone).await;
    let models: Models = models(model);
    run(job(task), late, &models, &guard, owner, &Stop::default()).await
}

#[tokio::test(start_paused = true)]
async fn a_price_that_came_up_while_the_model_was_thinking_counts() {
    let price = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&price);
    let model = Arc::new(ScriptedModel::rule(move |question| {
        let screen = screen_of(question);
        let deed = if !screen.contains("app=\"Gem Garden\"") {
            json!({ "act": "open", "app": "Gem Garden" })
        } else if screen.contains("£9.99") {
            json!({ "act": "give_up", "say": "It costs money." })
        } else {
            // The model has seen a harmless page, and the price loads before it has answered.
            seen.store(true, Ordering::Relaxed);
            json!({ "act": "tap", "on": "\"Daily reward\"" })
        };
        Some(json!({ "why": "it is the way", "do": [deed] }))
    }));
    let late = Late { phone: FakePhone::default(), price };
    let report = fly_late(&late, REWARD, &model, &Listener::default()).await;
    assert!(
        matches!(&report.outcome, Outcome::Money(why) if why.contains("“Daily reward”")),
        "{:?}",
        report.outcome
    );
    assert_eq!(what(&report), ["Opened Gem Garden"], "the button was not touched");
    let told = words(model.asked().last().unwrap());
    assert!(told.contains("Tap “Daily reward” was not done: this could spend money"), "{told}");
}

#[tokio::test(start_paused = true)]
async fn a_yes_is_no_yes_to_what_came_up_meanwhile() {
    let price = Arc::new(AtomicBool::new(false));
    let late = Late { phone: FakePhone::default(), price: Arc::clone(&price) };
    let model = script([
        json!([{ "act": "open", "app": "Chatter" }]),
        json!([{ "act": "tap", "on": "\"Robin\"" }]),
        json!([{ "act": "write", "on": "Write a message", "text": "Hello" }]),
        json!([{ "act": "tap", "on": "\"Send\"" }]),
        json!([{ "act": "give_up", "say": "Something wants money." }]),
    ]);
    let report = fly_late(&late, "Say hello to Robin in Chatter.", &model, &SlowOwner(price)).await;
    assert!(matches!(report.outcome, Outcome::Money(_)), "{:?}", report.outcome);
    assert_eq!(late.phone.facts("com.example.chatter")["Robin"], json!([]));
}
