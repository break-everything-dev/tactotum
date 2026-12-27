//! What a model can want, and how it has to say so.

use serde_json::{Value, json};
use tactotum_core::gesture::{Direction, Key};

/// One thing that a model wants.
#[derive(Debug, Clone, PartialEq)]
pub enum Wish {
    /// Bring an app to the front, by the name that people use.
    Open(String),
    /// Touch the thing with this number.
    Tap(i64),
    /// Touch it twice.
    DoubleTap(i64),
    /// Touch and hold it.
    Hold(i64),
    /// Touch a place in the picture.
    TapAt {
        /// As the model counts, see `Places`.
        x: f64,
        /// Downwards.
        y: f64,
        /// What is there.
        what: String,
    },
    /// Write into a field.
    Write {
        /// Its number.
        on: i64,
        /// What to write instead of what is in it.
        text: String,
        /// Press "enter" afterwards.
        enter: bool,
    },
    /// See more of a list.
    Scroll(Direction),
    /// Press a key.
    Press(Key),
    /// Give the app time.
    Wait,
    /// See a picture of the screen.
    Look,
    /// Search what happened in earlier runs.
    Search(String),
    /// The task is done. With a sentence about the result.
    Done(String),
    /// It cannot be done.
    GiveUp(String),
    /// Only the owner can go on.
    AskOwner(String),
}

/// Wishes without the texts that are to be written: those are for somebody else than who reads a log.
pub fn for_the_log(wishes: &[Wish]) -> String {
    let words = wishes.iter().map(|wish| match wish {
        Wish::Write { on, text, enter } => {
            format!("Write {{ on: {on}, letters: {}, enter: {enter} }}", text.chars().count())
        }
        other => format!("{other:?}"),
    });
    words.collect::<Vec<_>>().join(", ")
}

/// What a model has decided.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Decision {
    /// In a few words.
    pub why: String,
    /// In order. Those behind the first are only done if everything is still as it was expected.
    pub wishes: Vec<Wish>,
}

/// What may be said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Possible {
    /// The model has been given a picture and may name places in it.
    pub picture: bool,
    /// There is a model that can see, so that a picture can be asked for.
    pub eyes: bool,
    /// The task has a journal.
    pub journal: bool,
}

/// The keys that a model may press, and what we call them.
const KEYS: [(&str, Key); 9] = [
    ("back", Key::Back),
    ("home", Key::Home),
    ("enter", Key::Enter),
    ("recent_apps", Key::Recents),
    ("notifications", Key::Notifications),
    ("quick_settings", Key::QuickSettings),
    ("louder", Key::VolumeUp),
    ("softer", Key::VolumeDown),
    ("play_pause", Key::PlayPause),
];

fn wish(act: &str, fields: &[(&str, Value)]) -> Value {
    let mut properties = json!({ "act": { "type": "string", "enum": [act] } });
    let mut required = vec!["act"];
    for (name, schema) in fields {
        properties[*name] = schema.clone();
        if *name != "enter" {
            required.push(name);
        }
    }
    json!({ "type": "object", "properties": properties, "required": required, "additionalProperties": false })
}

/// The JSON schema of a decision.
///
/// The words matter to small models. Nearly all of them say "press" when they mean a button, so no other thing may be
/// called that.
pub fn schema(possible: Possible) -> Value {
    let number = || json!({ "type": "integer" });
    let text = || json!({ "type": "string" });
    let keys: Vec<&str> = KEYS.iter().map(|(name, _)| *name).collect();
    let mut choices = vec![
        wish("tap", &[("on", number())]),
        wish("open", &[("app", text())]),
        wish("write", &[("on", number()), ("text", text()), ("enter", json!({ "type": "boolean" }))]),
        wish("scroll", &[("way", json!({ "type": "string", "enum": ["down", "up", "left", "right"] }))]),
        wish("key", &[("name", json!({ "type": "string", "enum": keys }))]),
        wish("hold", &[("on", number())]),
        wish("double_tap", &[("on", number())]),
        wish("wait", &[]),
        wish("done", &[("say", text())]),
        wish("ask_owner", &[("say", text())]),
        wish("give_up", &[("say", text())]),
    ];
    if possible.picture {
        choices.insert(1, wish("tap_at", &[("what", text()), ("x", number()), ("y", number())]));
    } else if possible.eyes {
        choices.push(wish("look", &[]));
    }
    if possible.journal {
        choices.push(wish("search_journal", &[("words", text())]));
    }
    json!({
        "type": "object",
        "properties": { "why": text(), "do": { "type": "array", "minItems": 1, "items": { "anyOf": choices } } },
        "required": ["why", "do"],
        "additionalProperties": false,
    })
}

/// Reads an answer that follows the [`schema`].
pub fn read(answer: &Value) -> Decision {
    let wishes = answer["do"].as_array().into_iter().flatten().filter_map(read_wish);
    Decision {
        why: answer["why"].as_str().unwrap_or_default().trim().to_owned(),
        // Whoever plans further ahead than this is guessing.
        wishes: wishes.take(5).collect(),
    }
}

fn read_wish(wish: &Value) -> Option<Wish> {
    let text = |name: &str| wish[name].as_str().map(|text| text.trim().to_owned());
    let on = || wish["on"].as_i64();
    Some(match wish["act"].as_str()? {
        "open" => Wish::Open(text("app")?),
        "tap" => Wish::Tap(on()?),
        "double_tap" => Wish::DoubleTap(on()?),
        "hold" => Wish::Hold(on()?),
        "tap_at" => {
            let what = text("what").unwrap_or_default();
            Wish::TapAt { x: wish["x"].as_f64()?, y: wish["y"].as_f64()?, what }
        }
        "write" => {
            // Spaces at the ends may be meant.
            let written = wish["text"].as_str()?.to_owned();
            Wish::Write { on: on()?, text: written, enter: wish["enter"].as_bool().unwrap_or_default() }
        }
        "scroll" => Wish::Scroll(match wish["way"].as_str()? {
            "up" => Direction::Up,
            "left" => Direction::Left,
            "right" => Direction::Right,
            _ => Direction::Down,
        }),
        "key" => Wish::Press(KEYS.iter().find(|(name, _)| wish["name"] == *name)?.1),
        "wait" => Wish::Wait,
        "look" => Wish::Look,
        "search_journal" => Wish::Search(text("words")?),
        "done" => Wish::Done(text("say")?),
        "give_up" => Wish::GiveUp(text("say")?),
        "ask_owner" => Wish::AskOwner(text("say")?),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_log_does_not_repeat_what_is_written_to_somebody() {
        let write = Wish::Write { on: 2, text: "See you at six".into(), enter: true };
        let log = for_the_log(&[write, Wish::Tap(3)]);
        assert_eq!(log, "Write { on: 2, letters: 14, enter: true }, Tap(3)");
    }

    #[test]
    fn a_decision_is_read_in_order_and_not_too_far_ahead() {
        let answer = json!({ "why": "write, then send", "do": [
            { "act": "write", "on": 3, "text": "Hello ", "enter": true },
            { "act": "key", "name": "back" },
            { "act": "fly" },
            { "act": "tap", "on": 1 }, { "act": "tap", "on": 2 }, { "act": "tap", "on": 3 }, { "act": "tap", "on": 4 },
        ] });
        let decision = read(&answer);
        assert_eq!(decision.why, "write, then send");
        assert_eq!(decision.wishes.len(), 5);
        assert_eq!(decision.wishes[0], Wish::Write { on: 3, text: "Hello ".into(), enter: true });
        assert_eq!(decision.wishes[1], Wish::Press(Key::Back));
        assert_eq!(decision.wishes[2], Wish::Tap(1));
    }

    #[test]
    fn only_what_is_possible_can_be_said() {
        let says =
            |possible: Possible, act: &str| schema(possible).to_string().contains(&format!("[\"{act}\"]"));
        let blind = Possible { picture: false, eyes: false, journal: false };
        assert!(!says(blind, "look") && !says(blind, "tap_at") && !says(blind, "search_journal"));
        assert!(says(Possible { eyes: true, ..blind }, "look"));
        assert!(says(Possible { picture: true, ..blind }, "tap_at"));
        assert!(says(Possible { journal: true, ..blind }, "search_journal"));
    }
}
