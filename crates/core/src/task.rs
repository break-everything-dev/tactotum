//! A task: what to do, in plain English.

use serde::{Deserialize, Serialize};

use crate::phone::PhoneId;

/// The name of a task's file without its ending, such as `evening-lights`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TaskId(pub String);

/// What a task remembers from one run to the next.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Memory {
    /// Nothing. Each run stands alone.
    #[default]
    Off,
    /// A notebook of its own.
    Own,
    /// A notebook that it shares with other tasks, by name.
    Shared(String),
}

/// What to do if somebody is using the phone when a task is due.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WhenInUse {
    /// Wait until the phone has been left alone for a while.
    #[default]
    Wait,
    /// Skip this time.
    Skip,
    /// Do it all the same.
    Run,
}

/// What a task may do beyond looking, tapping and writing. Never includes money.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Allowed {
    /// Send or publish something that other people see. Without it the run stops and asks.
    pub send: bool,
    /// Delete, uninstall or reset something. Without it the run stops and asks.
    pub delete: bool,
    /// Packages that it may use. Empty: every app that does not deal with money.
    pub apps: Vec<String>,
}

/// A task as its owner has written it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    /// The name of its file.
    pub id: TaskId,
    /// What people call it.
    pub title: String,
    /// What to do, in plain English.
    pub instructions: String,
    /// When, in plain English, as it was written. Empty: only when told to.
    pub when: String,
    /// The schedule is in force.
    pub enabled: bool,
    /// On which phone, or on the only one.
    pub phone: Option<PhoneId>,
    /// What it remembers.
    pub memory: Memory,
    /// What it may do.
    pub allowed: Allowed,
    /// What to do if somebody is using the phone.
    pub in_use: WhenInUse,
    /// Give up after this many minutes.
    pub minutes: u32,
    /// Keep a film of each run.
    pub film: bool,
    /// Which set of models from the settings to use instead of the usual one.
    pub models: Option<String>,
}

/// The first words of the instructions, for a task that nobody has given a title.
pub fn title_from(instructions: &str) -> String {
    const LONGEST: usize = 48;
    /// A title that is cut off does not end with one of these.
    const LITTLE: &[&str] =
        &["a", "an", "the", "and", "or", "to", "of", "in", "on", "at", "for", "with", "my", "that", "if"];
    let line = crate::text::plain(instructions.trim().lines().next().unwrap_or_default(), usize::MAX);
    let mut words: Vec<&str> = Vec::new();
    let (mut length, mut is_cut) = (0, false);
    for word in line.split(' ') {
        length += word.chars().count() + 1;
        // The first word stands there however long it is.
        if length > LONGEST + 1 && !words.is_empty() {
            is_cut = true;
            break;
        }
        words.push(word);
        // "at 22:30" and "example.com" go on.
        if word.ends_with(['.', ';', ':', '!', '?']) {
            break;
        }
    }
    while is_cut && words.len() > 1 && words.last().is_some_and(|word| LITTLE.contains(word)) {
        words.pop();
    }
    let title = words.join(" ");
    let title = title.trim_end_matches(['.', ';', ':', ',', '!']);
    let title =
        if title.chars().count() > LONGEST { crate::text::plain(title, LONGEST) } else { title.to_owned() };
    if is_cut { format!("{title}…") } else { title }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_is_made_of_whole_words() {
        for (instructions, title) in [
            ("Open Chatter and send Robin a good morning.", "Open Chatter and send Robin a good morning"),
            ("Turn off the lamps at 22:30. Then lock the door.", "Turn off the lamps at 22:30"),
            (
                "Open the settings and tell me how full the battery is",
                "Open the settings and tell me how full…",
            ),
            (
                "Look for a train to the sea, and write down the first two",
                "Look for a train to the sea, and write down…",
            ),
            ("  Gems\nCollect the reward", "Gems"),
            ("", ""),
        ] {
            assert_eq!(title_from(instructions), title);
        }
        assert!(title_from(&"x".repeat(200)).chars().count() <= 50);
    }
}
