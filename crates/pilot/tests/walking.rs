//! What was worked out once is walked, and mended where it does not fit any more.

#![allow(clippy::unwrap_used, reason = "a test that cannot go on should stop")]

mod common;

use std::{sync::Arc, time::Duration};

use common::*;
use serde_json::json;
use tactotum_core::{
    route::{Route, RouteDeed},
    run::{Outcome, Source},
    task::Allowed,
};
use tactotum_pilot::{Job, Models, Report, RouteNews};
use tactotum_testkit::{Dress, FakePhone, Language, ScriptedModel, Trouble};

const GEMS: &str = "com.example.gems";
const LEFT_CHEST: &str = "Play a level in Gem Garden: open the left chest.";
const WATER: &str = "Water the garden in Mosaic.";

fn walk(instructions: &str, route: &Route) -> Job {
    Job { route: Some(route.clone()), ..job(instructions) }
}

/// Walks without having anybody to ask.
async fn alone(phone: &FakePhone, instructions: &str, route: &Route) -> Report {
    fly(phone, walk(instructions, route), &Models::default()).await
}

async fn reward_route() -> Route {
    let phone = FakePhone::default();
    let model = script(reward_answers());
    let report = fly(&phone, job(REWARD), &models(&model)).await;
    is_done(&report);
    assert_eq!(phone.facts(GEMS)["reward"], false);
    learned(&report)
}

#[tokio::test(start_paused = true)]
async fn the_second_time_nobody_has_to_be_asked() {
    let route = lamp_route().await;
    assert_eq!(route.in_words(), ["Open Lumen", "Tap “Living room”", "Tap “Ceiling lamp”"]);
    let phone = FakePhone::default();
    let began = tokio::time::Instant::now();
    let report = alone(&phone, LAMP, &route).await;
    assert_eq!(report.outcome, Outcome::Done("The ceiling lamp in the living room is on.".into()));
    assert!(lamp_is_on(&phone));
    assert_eq!((report.effort.questions, report.effort.steps_known, report.effort.steps_decided), (0, 3, 0));
    assert!(report.steps.iter().all(|step| step.source == Source::Route));
    assert!(began.elapsed() < Duration::from_secs(2), "it took {:?}", began.elapsed());
    let kept = learned(&report);
    assert_eq!((kept.walked, kept.failed), (1, 0));
}

#[tokio::test(start_paused = true)]
async fn a_lamp_that_is_on_already_is_left_on() {
    let route = lamp_route().await;
    let phone = FakePhone::default();
    is_done(&alone(&phone, LAMP, &route).await);
    let again = alone(&phone, LAMP, &route).await;
    is_done(&again);
    assert!(lamp_is_on(&phone), "it was switched off again");
    assert!(!what(&again).iter().any(|step| step.contains("Ceiling lamp")), "{:?}", what(&again));
    // The step was not needed today, and is still known.
    let kept = learned(&again);
    assert!(kept.in_words().iter().any(|step| step == "Tap “Ceiling lamp”"), "{:?}", kept.in_words());
}

#[tokio::test(start_paused = true)]
async fn a_route_works_every_day() {
    let mut route = reward_route().await;
    let phone = FakePhone::new(3);
    for day in 0..5 {
        let report = alone(&phone, REWARD, &route).await;
        is_done(&report);
        assert_eq!(phone.facts(GEMS)["reward"], false, "day {day}");
        route = learned(&report);
        phone.new_day();
    }
    assert_eq!(route.walked, 5);
    assert_eq!(route.in_words(), ["Open Gem Garden", "Tap “Daily reward”", "Tap “Collect”"]);
}

#[tokio::test(start_paused = true)]
async fn an_app_that_was_left_somewhere_else_is_led_back() {
    let route = lamp_route().await;
    let phone = FakePhone::default();
    // Somebody has looked at the lights in the kitchen.
    let model = script([
        json!([{ "act": "open", "app": "Lumen" }]),
        json!([{ "act": "tap", "on": "Kitchen" }]),
        json!([{ "act": "done", "say": "Seen." }]),
    ]);
    is_done(&fly(&phone, job("Look at the kitchen"), &models(&model)).await);
    let report = alone(&phone, LAMP, &route).await;
    is_done(&report);
    assert!(lamp_is_on(&phone));
    assert_eq!(
        what(&report),
        ["Opened Lumen", "Pressed back", "Tapped “Living room”", "Tapped “Ceiling lamp”"]
    );
    // The way back is no part of the route.
    assert_eq!(learned(&report).steps.len(), 3);
}

#[tokio::test(start_paused = true)]
async fn at_the_front_door_nobody_goes_back() {
    let route = reward_route().await;
    let phone = FakePhone::default();
    is_done(&alone(&phone, REWARD, &route).await);
    // The same day again: there is no reward any more, and only a model can say that this is all right.
    let model = script([json!([{ "act": "done", "say": "The reward has been collected already." }])]);
    let report = fly(&phone, walk(REWARD, &route), &models(&model)).await;
    is_done(&report);
    assert_eq!(what(&report), ["Opened Gem Garden"]);
}

#[tokio::test(start_paused = true)]
async fn after_a_no_the_next_run_begins_with_an_empty_field() {
    const HELLO: &str = "Send Robin the message “Hello” in Chatter.";
    let phone = FakePhone::default();
    let model = script([
        json!([{ "act": "open", "app": "Chatter" }]),
        json!([{ "act": "tap", "on": "Robin" }]),
        json!([{ "act": "write", "on": "Write a message", "text": "Hello" }]),
        json!([{ "act": "tap", "on": "\"Send\"" }]),
        json!([{ "act": "done", "say": "Robin has the message." }]),
    ]);
    let mut allowed = job(HELLO);
    allowed.allowed.send = true;
    let route = learned(&fly(&phone, allowed.clone(), &models(&model)).await);
    let phone = FakePhone::default();
    alone(&phone, HELLO, &route).await;
    let chatter = phone.facts("com.example.chatter");
    assert_eq!((&chatter["Robin"], &chatter["drafts"]["Robin"]), (&json!([]), &json!("")));
    let report = fly(&phone, Job { route: Some(route), ..allowed }, &Models::default()).await;
    is_done(&report);
    assert_eq!(phone.facts("com.example.chatter")["Robin"], json!(["Hello"]));
}

#[tokio::test(start_paused = true)]
async fn an_update_that_renames_and_moves_everything_is_no_trouble() {
    let route = lamp_route().await;
    let phone = FakePhone::default();
    phone.dress(LUMEN, Dress { updated: true, language: Language::English });
    let report = alone(&phone, LAMP, &route).await;
    is_done(&report);
    assert!(lamp_is_on(&phone));
    let updated = learned(&report);
    let again = FakePhone::default();
    again.dress(LUMEN, Dress { updated: true, language: Language::English });
    is_done(&alone(&again, LAMP, &updated).await);
}

#[tokio::test(start_paused = true)]
async fn buttons_that_say_a_little_more_are_recognised() {
    let route = reward_route().await;
    let phone = FakePhone::default();
    // "Daily reward" is called "Daily rewards" now, and "Collect" "Collect it". So much is different that somebody has
    // to say whether it is the right place in the end, but nobody has to show the way.
    phone.dress(GEMS, Dress { updated: true, language: Language::English });
    let model = script([json!([{ "act": "done", "say": "The daily reward has been collected." }])]);
    let report = fly(&phone, walk(REWARD, &route), &models(&model)).await;
    is_done(&report);
    assert_eq!(phone.facts(GEMS)["reward"], false);
    assert_eq!((report.effort.questions, report.effort.steps_decided), (1, 0));
    phone.new_day();
    let report = alone(&phone, REWARD, &learned(&report)).await;
    is_done(&report);
    assert_eq!(phone.facts(GEMS)["reward"], false);
}

#[tokio::test(start_paused = true)]
async fn another_language_needs_help_once() {
    let route = lamp_route().await;
    let phone = FakePhone::default();
    phone.dress(LUMEN, Dress { updated: false, language: Language::German });
    let model = script([
        json!([{ "act": "tap", "on": "Wohnzimmer" }]),
        json!([{ "act": "tap", "on": "Deckenlampe" }]),
        json!([{ "act": "done", "say": "The ceiling lamp in the living room is on." }]),
        json!({ "anew": [] }),
    ]);
    let report = fly(&phone, walk(LAMP, &route), &models(&model)).await;
    is_done(&report);
    assert!(lamp_is_on(&phone));
    let german = learned(&report);
    assert_eq!(german.in_words(), ["Open Lumen", "Tap “Wohnzimmer”", "Tap “Deckenlampe”"]);
    let phone = FakePhone::default();
    phone.dress(LUMEN, Dress { updated: false, language: Language::German });
    let report = alone(&phone, LAMP, &german).await;
    is_done(&report);
    assert_eq!(report.effort.questions, 0);
}

#[tokio::test(start_paused = true)]
async fn questions_and_advertisements_are_put_aside() {
    let route = lamp_route().await;
    let phone = FakePhone::default();
    phone.trouble(Trouble { question_after: Some(1), ..Trouble::default() });
    let report = alone(&phone, LAMP, &route).await;
    is_done(&report);
    assert!(lamp_is_on(&phone));
    assert!(what(&report).contains(&"Tapped “Not now”".to_owned()), "{:?}", what(&report));
    assert_eq!(learned(&report).steps.len(), 3, "the question is no part of the route");

    // An advertisement whose cross comes after three seconds.
    let phone = FakePhone::default();
    let model = script([
        json!([{ "act": "open", "app": "Gem Garden" }]),
        json!([{ "act": "tap", "on": "\"Play\"" }]),
        json!([{ "act": "tap", "on": "\"Left\"" }]),
        json!([{ "act": "tap", "on": "Continue" }]),
        json!([{ "act": "done", "say": "The left chest has been opened." }]),
    ]);
    let first = fly(&phone, job(LEFT_CHEST), &models(&model)).await;
    is_done(&first);
    let phone = FakePhone::default();
    phone.trouble(Trouble { adverts: 100, ..Trouble::default() });
    let report = alone(&phone, LEFT_CHEST, &learned(&first)).await;
    is_done(&report);
    assert_eq!(phone.facts(GEMS)["level"], 13);
    assert_eq!(
        what(&report).iter().filter(|step| *step == "Tapped “Close”").count(),
        2,
        "{:?}",
        what(&report)
    );
}

#[tokio::test(start_paused = true)]
async fn slow_pages_are_waited_for_and_no_longer_than_needed() {
    let route = lamp_route().await;
    let phone = FakePhone::default();
    phone.trouble(Trouble { slow_millis: 6_000, ..Trouble::default() });
    let began = tokio::time::Instant::now();
    is_done(&alone(&phone, LAMP, &route).await);
    assert!(lamp_is_on(&phone));
    assert!(began.elapsed() < Duration::from_secs(14), "{:?}", began.elapsed());
}

#[tokio::test(start_paused = true)]
async fn what_vanishes_on_the_way_is_found_again() {
    let route = lamp_route().await;
    for at in 1..=3 {
        let phone = FakePhone::default();
        phone.trouble(Trouble { vanish_at: Some(at), ..Trouble::default() });
        is_done(&alone(&phone, LAMP, &route).await);
        assert!(lamp_is_on(&phone), "gesture {at}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_crash_is_handed_over_and_overcome() {
    let route = lamp_route().await;
    let phone = FakePhone::default();
    phone.trouble(Trouble { crash_after: Some(2), ..Trouble::default() });
    let model = script([
        json!([{ "act": "open", "app": "Lumen" }]),
        json!([{ "act": "tap", "on": "Living room" }]),
        json!([{ "act": "tap", "on": "Ceiling lamp" }]),
        json!([{ "act": "done", "say": "The lamp is on." }]),
    ]);
    let report = fly(&phone, walk(LAMP, &route), &models(&model)).await;
    is_done(&report);
    assert!(lamp_is_on(&phone));
    assert!(report.effort.questions <= 3, "it went on by itself as soon as it could: {:?}", what(&report));
}

#[tokio::test(start_paused = true)]
async fn nobody_is_asked_whether_a_button_of_the_app_depends_on_the_day() {
    let phone = FakePhone::default();
    // "Play" stands between "Previous" and "Next", "Daily reward" below "Play".
    let calm = "I would like to hear Morning coffee. Use Tonic.";
    let model = script([
        json!([{ "act": "open", "app": "Tonic" }]),
        json!([{ "act": "tap", "on": "Morning coffee" }]),
        json!([{ "act": "tap", "on": "\"Play\"" }]),
        json!([{ "act": "done", "say": "It is playing." }]),
    ]);
    let route = learned(&fly(&phone, job(calm), &models(&model)).await);
    assert_eq!(model.asked().len(), 4, "nobody was asked which steps depend on the day");
    is_done(&alone(&FakePhone::default(), calm, &route).await);
    let game = "Open Gem Garden and pick up today's reward.";
    let model = script(reward_answers());
    let route = learned(&fly(&phone, job(game), &models(&model)).await);
    assert_eq!(model.asked().len(), 4);
    is_done(&alone(&FakePhone::default(), game, &route).await);
}

#[tokio::test(start_paused = true)]
async fn a_step_whose_effect_cannot_be_seen_is_part_of_the_way() {
    // The basket fills without a word, so the step looks as if it had been in vain.
    const UMBRELLA: &str = "Put the umbrella into the basket in Bazaar, but do not order it.";
    let phone = FakePhone::default();
    let model = script([
        json!([{ "act": "open", "app": "Bazaar" }]),
        json!([{ "act": "tap", "on": "Umbrella" }]),
        json!([{ "act": "tap", "on": "Add to basket" }]),
        json!([{ "act": "tap", "on": "\"Basket\"" }]),
        json!([{ "act": "done", "say": "The umbrella is in the basket." }]),
    ]);
    let route = learned(&fly(&phone, job(UMBRELLA), &models(&model)).await);
    assert_eq!(phone.facts("com.example.bazaar")["basket"], json!(["Umbrella"]));
    let phone = FakePhone::default();
    is_done(&alone(&phone, UMBRELLA, &route).await);
    assert_eq!(phone.facts("com.example.bazaar")["basket"], json!(["Umbrella"]));
}

#[tokio::test(start_paused = true)]
async fn two_messages_are_sent_from_memory() {
    const TWO: &str = "In Chatter, write “I am late” to Robin and “Good night” to Mum.";
    let write = |text: &str| json!([{ "act": "write", "on": "Write a message", "text": text }]);
    let send = || json!([{ "act": "tap", "on": "\"Send\"" }]);
    let model = script([
        json!([{ "act": "open", "app": "Chatter" }]),
        json!([{ "act": "tap", "on": "\"Robin\"" }]),
        write("I am late"),
        send(),
        // The first one closes the keyboard, as on every Android.
        json!([{ "act": "key", "name": "back" }]),
        json!([{ "act": "key", "name": "back" }]),
        json!([{ "act": "tap", "on": "\"Mum\"" }]),
        write("Good night"),
        send(),
        json!([{ "act": "done", "say": "Both have their message." }]),
    ]);
    let mut job = job(TWO);
    job.allowed.send = true;
    let phone = FakePhone::default();
    let route = learned(&fly(&phone, job.clone(), &models(&model)).await);
    let both_have_one = |phone: &FakePhone| {
        let chatter = phone.facts("com.example.chatter");
        assert_eq!(chatter["Mum"], json!(["Not yet!", "Good night"]));
        assert_eq!(chatter["Robin"], json!(["I am late"]));
    };
    both_have_one(&phone);
    let phone = FakePhone::default();
    is_done(&fly(&phone, Job { route: Some(route), ..job }, &Models::default()).await);
    both_have_one(&phone);
}

#[tokio::test(start_paused = true)]
async fn choices_that_depend_on_the_day_are_made_anew() {
    const LEVEL: &str = "Play one level in Gem Garden and open the chest with the gem.";
    let clever = || {
        Arc::new(ScriptedModel::rule(|question| {
            let text = question.messages[0]
                .parts
                .iter()
                .filter_map(|part| match part {
                    tactotum_core::ports::Part::Text(text) => Some(text.as_str()),
                    tactotum_core::ports::Part::Picture(_) => None,
                })
                .collect::<Vec<_>>()
                .join("\n");
            if text.contains("STEPS THAT MAY DEPEND ON THE DAY") {
                assert!(text.contains("1. Tap “"), "{text}");
                return Some(json!({ "anew": [1] }));
            }
            let screen = &text[text.rfind("<screen").unwrap()..];
            // It knows how the riddle works.
            let chest = |screen: &str| {
                let level: usize =
                    screen.split("Level ").nth(1).unwrap().split('"').next().unwrap().parse().unwrap();
                ["\"Left\"", "\"Middle\"", "\"Right\""][level % 3]
            };
            let deed = if screen.contains("complete!") {
                json!({ "act": "tap", "on": "Continue" })
            } else if screen.contains("hides the gem") {
                json!({ "act": "tap", "on": chest(screen) })
            } else if text.contains("Tap “Continue”") {
                json!({ "act": "done", "say": "The gem has been found." })
            } else if screen.contains("\"Play\"") {
                json!({ "act": "tap", "on": "\"Play\"" })
            } else {
                json!({ "act": "open", "app": "Gem Garden" })
            };
            Some(json!({ "why": "it is the way", "do": [deed] }))
        }))
    };
    let phone = FakePhone::default();
    let first = fly(&phone, job(LEVEL), &models(&clever())).await;
    is_done(&first);
    let route = learned(&first);
    let judged: Vec<bool> = route.steps.iter().map(|step| step.judgement).collect();
    assert_eq!(judged, [false, false, true, false], "{:?}", route.in_words());
    let second = fly(&phone, walk(LEVEL, &route), &models(&clever())).await;
    is_done(&second);
    assert_eq!(phone.facts(GEMS)["level"], 14, "another chest was the right one");
    assert_eq!((second.effort.questions, second.effort.steps_known), (1, 3), "{:?}", what(&second));
    assert!(learned(&second).steps[2].judgement, "and it stays that way");
}

#[tokio::test(start_paused = true)]
async fn what_somebody_wants_to_know_is_asked_each_time() {
    const HOW_MANY: &str = "Tell me how many coins there are in Gem Garden.";
    let phone = FakePhone::default();
    let model = script([
        json!([{ "act": "open", "app": "Gem Garden" }]),
        json!([{ "act": "done", "say": "There are 340 coins." }]),
    ]);
    let first = fly(&phone, job(HOW_MANY), &models(&model)).await;
    let route = learned(&first);
    assert_eq!(route.says, None);
    let model = script([json!([{ "act": "done", "say": "There are 390 coins." }])]);
    let second = fly(&phone, walk(HOW_MANY, &route), &models(&model)).await;
    assert_eq!(second.outcome, Outcome::Done("There are 390 coins.".into()));
    assert_eq!(second.effort.questions, 1);
}

#[tokio::test(start_paused = true)]
async fn detours_are_not_learned() {
    let phone = FakePhone::default();
    let model = script([
        json!([{ "act": "open", "app": "Lumen" }]),
        json!([{ "act": "tap", "on": "Kitchen" }]),
        // Whoever leaves a page at once is asked whether that is meant.
        json!([{ "act": "key", "name": "back" }]),
        json!([{ "act": "key", "name": "back" }]),
        json!([{ "act": "scroll", "way": "down" }]),
        json!([{ "act": "tap", "on": "Living room" }]),
        json!([{ "act": "tap", "on": "Ceiling lamp" }]),
        json!([{ "act": "done", "say": "It is on." }]),
    ]);
    let report = fly(&phone, job(LAMP), &models(&model)).await;
    is_done(&report);
    assert_eq!(learned(&report).in_words(), ["Open Lumen", "Tap “Living room”", "Tap “Ceiling lamp”"]);
}

#[tokio::test(start_paused = true)]
async fn an_icon_on_the_home_screen_is_not_needed_twice() {
    let phone = FakePhone::default();
    let model = script([
        json!([{ "act": "tap", "on": "\"Lumen\"" }]),
        json!([{ "act": "tap", "on": "Living room" }]),
        json!([{ "act": "tap", "on": "Ceiling lamp" }]),
        json!([{ "act": "done", "say": "It is on." }]),
    ]);
    let report = fly(&phone, job(LAMP), &models(&model)).await;
    let route = learned(&report);
    assert!(
        matches!(&route.steps[0].deed, RouteDeed::Open { package, .. } if package == LUMEN),
        "{:?}",
        route.in_words()
    );
    let phone = FakePhone::default();
    phone.arrange_home(&["com.example.tonic"]);
    is_done(&alone(&phone, LAMP, &route).await);
    assert!(lamp_is_on(&phone));
}

#[tokio::test(start_paused = true)]
async fn a_long_list_is_scrolled_until_the_thing_is_there() {
    const CALM: &str = "Play Evening calm in Tonic.";
    let phone = FakePhone::default();
    let model = script([
        json!([{ "act": "open", "app": "Tonic" }]),
        json!([{ "act": "scroll", "way": "down" }]),
        json!([{ "act": "tap", "on": "Evening calm" }]),
        json!([{ "act": "tap", "on": "\"Play\"" }]),
        json!([{ "act": "done", "say": "Evening calm is playing." }]),
    ]);
    let report = fly(&phone, job(CALM), &models(&model)).await;
    is_done(&report);
    let phone = FakePhone::default();
    let report = alone(&phone, CALM, &learned(&report)).await;
    is_done(&report);
    assert_eq!(phone.facts("com.example.tonic"), json!({ "playlist": "Evening calm", "playing": true }));
}

#[tokio::test(start_paused = true)]
async fn sending_needs_the_same_permission_on_a_known_route() {
    const HELLO: &str = "Send Robin the message “Hello” in Chatter.";
    let phone = FakePhone::default();
    let model = script([
        json!([{ "act": "open", "app": "Chatter" }]),
        json!([{ "act": "tap", "on": "Robin" }]),
        json!([{ "act": "write", "on": "Write a message", "text": "Hello" }]),
        json!([{ "act": "tap", "on": "\"Send\"" }]),
        json!([{ "act": "done", "say": "Robin has the message." }]),
    ]);
    let mut allowed = job(HELLO);
    allowed.allowed = Allowed { send: true, ..Allowed::default() };
    let route = learned(&fly(&phone, allowed.clone(), &models(&model)).await);
    let phone = FakePhone::default();
    let report = alone(&phone, HELLO, &route).await;
    assert!(matches!(report.outcome, Outcome::Declined(_)), "{:?}", report.outcome);
    assert_eq!(phone.facts("com.example.chatter")["Robin"], json!([]));
    let phone = FakePhone::default();
    let report = fly(&phone, Job { route: Some(route), ..allowed }, &Models::default()).await;
    is_done(&report);
    assert_eq!(phone.facts("com.example.chatter")["Robin"], json!(["Hello"]));
}

#[tokio::test(start_paused = true)]
async fn a_painted_app_is_walked_with_one_look_for_each_step() {
    let phone = FakePhone::default();
    let eyes = Arc::new(
        ScriptedModel::rule(|question| {
            let text = format!("{:?}", question.messages[0].parts);
            if question.instructions.starts_with("You are shown") {
                let place = if text.contains("“the start button”") { (500, 710) } else { (280, 790) };
                return Some(json!({ "there": true, "x": place.0, "y": place.1 }));
            }
            let deed = if text.contains("the water button") {
                json!({ "act": "done", "say": "The garden is watered." })
            } else if text.contains("the start button") {
                json!({ "act": "tap_at", "what": "the water button", "x": 280, "y": 790 })
            } else if text.contains("Picture {") {
                json!({ "act": "tap_at", "what": "the start button", "x": 500, "y": 710 })
            } else {
                json!({ "act": "open", "app": "Mosaic" })
            };
            Some(json!({ "why": "I see it", "do": [deed] }))
        })
        .can(tactotum_core::ports::Abilities { sees: true, ..Default::default() }),
    );
    let first = fly(&phone, job(WATER), &models(&eyes)).await;
    is_done(&first);
    assert_eq!(learned(&first).in_words(), ["Open Mosaic", "Tap the start button", "Tap the water button"]);
    let phone = FakePhone::default();
    let second = fly(&phone, walk(WATER, &learned(&first)), &models(&eyes)).await;
    is_done(&second);
    assert_eq!(phone.facts("com.example.mosaic")["watered"], true);
    assert_eq!(second.effort.steps_decided, 0);
}

#[tokio::test(start_paused = true)]
async fn a_route_that_leads_nowhere_is_forgotten_after_a_while() {
    let mut route = lamp_route().await;
    // The app has been turned inside out, and there is nobody to ask.
    let phone = FakePhone::default();
    phone.dress(LUMEN, Dress { updated: true, language: Language::German });
    for run in 1..=3 {
        let report = alone(&phone, LAMP, &route).await;
        assert!(matches!(report.outcome, Outcome::Failed(_)), "{:?}", report.outcome);
        match report.route {
            RouteNews::Keep(kept) => {
                assert_eq!(kept.failed, run);
                route = kept;
            }
            RouteNews::Forget => assert_eq!(run, 3),
            RouteNews::Same => panic!("it should be counted"),
        }
    }
}

#[tokio::test(start_paused = true)]
async fn other_instructions_need_another_route() {
    let route = lamp_route().await;
    let phone = FakePhone::default();
    let report = alone(&phone, "Turn off the ceiling lamp in the living room.", &route).await;
    assert!(matches!(report.outcome, Outcome::Failed(_)));
    assert_eq!(what(&report), [""; 0]);
}

/// What comes next can be seen already, but how a switch stands can be seen as well.
#[tokio::test(start_paused = true)]
async fn a_tap_on_a_switch_that_got_lost_is_done_again() {
    const BOTH: &str = "Switch the ceiling lamp and the reading lamp in the living room on.";
    let answers = || {
        script([
            json!([{ "act": "open", "app": "Lumen" }]),
            json!([{ "act": "tap", "on": "Living room" }]),
            json!([{ "act": "tap", "on": "Ceiling lamp" }]),
            json!([{ "act": "tap", "on": "Reading lamp" }]),
            json!([{ "act": "done", "say": "Both lamps are on." }]),
        ])
    };
    let first = FakePhone::default();
    let route = learned(&fly(&first, job(BOTH), &models(&answers())).await);
    let wanted = first.facts("com.example.lumen");
    for lose_at in [3, 4] {
        let phone = FakePhone::default();
        phone.trouble(Trouble { lose_at: Some(lose_at), ..Trouble::default() });
        let job = Job { route: Some(route.clone()), ..job(BOTH) };
        let report = fly(&phone, job, &Models::default()).await;
        assert_eq!(phone.facts("com.example.lumen"), wanted, "gesture {lose_at}: {:?}", what(&report));
        is_done(&report);
    }
}
