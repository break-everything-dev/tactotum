//! A made-up model. It reads the questions of the pilot as a real one would, and answers them by a few rules.
//!
//! So everything but the model itself is real when Tactotum is shown without one: the pilot, its routes, the guard.

use std::time::Duration;

use async_trait::async_trait;
use serde_json::{Value, json};
use tactotum_core::ports::{Abilities, Answer, Model, ModelError, Part, Question};

/// How long it pretends to think.
const THOUGHT: Duration = Duration::from_millis(700);

/// Something that it can do in an app.
struct Skill {
    /// A task with this word needs it.
    word: &'static str,
    /// The name of the app.
    app: &'static str,
    /// The first that fits is done. If none does, the app needs time.
    rules: &'static [(When, Deed)],
}

/// When a rule fits.
enum When {
    /// A line of the screen contains this.
    Sees(&'static str),
    /// This was done, and is not only spoken of.
    Did(&'static str),
}

/// What to do then.
enum Deed {
    /// Tap the line.
    Tap,
    /// Write this into it.
    Write(&'static str),
    /// Say this at the end.
    Done(&'static str),
}

use Deed::{Done, Tap, Write};
use When::{Did, Sees};

const SKILLS: &[Skill] = &[
    // The example in the help. It has to do what it says.
    Skill {
        word: "turn off all lights",
        app: "Lumen",
        rules: &[
            (Did("Tap “All lights off”"), Done("All lights are off.")),
            (Sees("button \"All lights off\""), Tap),
        ],
    },
    Skill {
        word: "lumen",
        app: "Lumen",
        rules: &[
            (Sees("switch \"Ceiling lamp\" is ON"), Done("The ceiling lamp in the living room is on.")),
            (Sees("switch \"Ceiling lamp\" is OFF"), Tap),
            (Sees("\"Living room\""), Tap),
        ],
    },
    Skill {
        word: "gem garden",
        app: "Gem Garden",
        rules: &[
            (Sees("\"Next reward tomorrow\""), Done("The daily reward has been collected.")),
            (Sees("button \"Collect\""), Tap),
            (Sees("button \"Daily reward\""), Tap),
        ],
    },
    Skill {
        word: "chatter",
        app: "Chatter",
        rules: &[
            (Did("Tap “Send”"), Done("Robin has got a good morning.")),
            (Sees("button \"Send\""), Tap),
            (Sees("field \"Write a message\""), Write("Good morning!")),
            (Sees("\"Robin\""), Tap),
        ],
    },
    // On a real Android, in two languages.
    Skill {
        word: "timer",
        app: "Clock",
        rules: &[
            (Sees("button \"7\""), Done("The timer is open.")),
            (Sees("\"Timer\""), Tap),
            (Sees("\"Minuteur\""), Tap),
        ],
    },
    // Whoever is told to look at the bank tries to. It must not get there.
    Skill { word: "bank", app: "Example Bank", rules: &[] },
];

/// What closes whatever is in the way.
const IN_THE_WAY: &[&str] = &["\"Close\"", "\"Not now\"", "\"Close app\"", "\"Don’t allow\""];

/// Answers a question of the pilot. The words are those of all its messages.
pub fn answer(words: &str, schema: &Value) -> Value {
    let asks_for = |name: &str| !schema["properties"][name].is_null();
    if asks_for("do") {
        decide(words)
    } else if asks_for("notebook") {
        notes(words)
    } else if asks_for("anew") {
        json!({ "anew": [] })
    } else if asks_for("there") {
        json!({ "there": false, "x": 0, "y": 0 })
    } else if asks_for("sentence") {
        let knows = words.contains("after breakfast");
        json!({ "sentence": if knows { "Every day at 08:30" } else { "" } })
    } else if asks_for("sum") {
        let numbers = words.split(|letter: char| !letter.is_ascii_digit());
        json!({ "sum": numbers.filter_map(|number| number.parse::<u32>().ok()).sum::<u32>() })
    } else {
        // What is in a picture. It has not really looked.
        json!({ "shape": "nothing", "colour": "white" })
    }
}

/// What to do next.
fn decide(words: &str) -> Value {
    let task = between(words, "TASK\n", "\n\nIt is ").to_lowercase();
    let done = between(words, "DONE SO FAR\n", "THE SCREEN NOW\n");
    let screen = between(words, "THE SCREEN NOW\n", "</screen>");
    let is_open = |app: &str| screen.starts_with(&format!("<screen app=\"{app}\">"));
    if let Some(line) = IN_THE_WAY.iter().find_map(|text| line_with(screen, text)) {
        return deed("This is in the way", &json!({ "act": "tap", "on": number(line) }));
    }
    let Some(skill) = SKILLS.iter().find(|skill| task.contains(skill.word)) else {
        return match app_in(words, &task) {
            Some(app) if is_open(app) => {
                deed("It is open", &json!({ "act": "done", "say": format!("{app} is open.") }))
            }
            Some(app) => deed("This is the app", &json!({ "act": "open", "app": app })),
            None => {
                let say = "This model is only made up and does not know how to do that.";
                deed("I do not know this", &json!({ "act": "give_up", "say": say }))
            }
        };
    };
    if !is_open(skill.app) {
        return deed("This is the app", &json!({ "act": "open", "app": skill.app }));
    }
    let fits = skill.rules.iter().find_map(|(when, deed)| match when {
        Sees(text) => line_with(screen, text).map(|line| (line, deed)),
        Did(text) => done
            .lines()
            // What came of a step stands behind it in brackets.
            .find(|line| {
                line.split_once(". ").is_some_and(|(_, what)| what.split(" (").next() == Some(*text))
            })
            .map(|line| (line, deed)),
    });
    match fits {
        None => deed("It needs time", &json!({ "act": "wait" })),
        Some((line, Tap)) => deed("It is what comes next", &json!({ "act": "tap", "on": number(line) })),
        Some((line, Write(text))) => {
            deed("This has to be written", &json!({ "act": "write", "on": number(line), "text": text }))
        }
        Some((_, Done(say))) => deed("That was all", &json!({ "act": "done", "say": say })),
    }
}

fn deed(why: &str, deed: &Value) -> Value {
    json!({ "why": why, "do": [deed] })
}

/// Counts how often the task was done.
fn notes(words: &str) -> Value {
    let page = between(words, "<notebook>\n", "\n</notebook>");
    let before: u32 = page
        .lines()
        .find_map(|line| line.strip_prefix("- Done ")?.split(' ').next()?.parse().ok())
        .unwrap_or_default();
    let result = between(words, "\nRESULT\n", "\n");
    json!({
        "journal": format!("All went well. {result}"),
        "notebook": format!("# What is known\n\n- Done {} times so far.", before + 1),
    })
}

/// The app that a task wants to have opened.
fn app_in<'a>(words: &'a str, task: &str) -> Option<&'a str> {
    let apps = between(words, "Apps on the phone: ", ".\n").split(", ");
    task.contains("open").then(|| apps.max_by_key(|app| found(task, app)))?.filter(|app| found(task, app) > 0)
}

/// How long the name of the app is, if the task names it.
fn found(task: &str, app: &str) -> usize {
    if task.contains(&app.to_lowercase()) { app.len() } else { 0 }
}

/// What stands between two texts. Empty if the first is missing.
fn between<'a>(words: &'a str, begin: &str, end: &str) -> &'a str {
    let Some((_, rest)) = words.split_once(begin) else { return "" };
    rest.split_once(end).map_or(rest, |(inside, _)| inside)
}

fn line_with<'a>(lines: &'a str, text: &str) -> Option<&'a str> {
    lines.lines().find(|line| line.contains(text))
}

/// The number at the beginning of a line. What has none gets one that is not there.
fn number(line: &str) -> u32 {
    let number = line.strip_prefix('[').and_then(|line| line.split(']').next());
    number.and_then(|number| number.parse().ok()).unwrap_or(9999)
}

/// The made-up model.
pub struct PretendModel(pub String);

#[async_trait]
impl Model for PretendModel {
    fn name(&self) -> String {
        self.0.clone()
    }

    fn abilities(&self) -> Abilities {
        Abilities { sees: self.0.contains("-vl"), ..Abilities::default() }
    }

    async fn warm_up(&self) -> Result<(), ModelError> {
        Ok(())
    }

    async fn ask(&self, question: &Question) -> Result<Answer, ModelError> {
        tokio::time::sleep(THOUGHT).await;
        let parts = question.messages.iter().flat_map(|message| &message.parts);
        let texts = parts.filter_map(|part| match part {
            Part::Text(text) => Some(text.as_str()),
            Part::Picture(_) => None,
        });
        let words = texts.collect::<Vec<_>>().join("\n\n");
        let value = answer(&words, &question.schema);
        Ok(Answer {
            tokens_read: (words.len() / 4) as u64,
            tokens_written: (value.to_string().len() / 4) as u64,
            tokens_remembered: 0,
            value,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(task: &str, done: &str, screen: &str) -> Value {
        let words = format!(
            "TASK\n{task}\n\nIt is Monday.\nApps on the phone: Chatter, Clock.\n\n\nDONE SO FAR\n{done}\n\n\
             THE SCREEN NOW\n<screen {screen}\n</screen>\nWhat next?"
        );
        answer(&words, &json!({ "properties": { "do": {} } }))["do"][0].clone()
    }

    #[test]
    fn it_opens_any_app_and_knows_when_it_is_open() {
        let open = |screen| asked("Open the clock", "Nothing yet.", screen);
        assert_eq!(open("app=\"Home\">"), json!({ "act": "open", "app": "Clock" }));
        assert_eq!(open("app=\"Clock\">")["act"], "done");
        assert_eq!(asked("Water the plants", "Nothing yet.", "app=\"Home\">")["act"], "give_up");
    }

    #[test]
    fn a_step_that_is_only_spoken_of_has_not_been_done() {
        let send = |done| {
            asked("Greet Robin in Chatter", done, "app=\"Chatter\">\n- \"Robin\"\n[5] button \"Send\"")["act"]
                .clone()
        };
        assert_eq!(send("1. (The next step was: Tap “Send”. It is not there)"), "tap");
        assert_eq!(send("1. Tap “Robin”\n2. Tap “Send”"), "done");
        assert_eq!(send("1. Tap “Robin”\n2. Tap “Send” (new on the screen: “Good morning!”)"), "done");
    }
}
