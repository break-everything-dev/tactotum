//! What surrounds the pages: where one can go, what stands in the way, and the icon next to the clock.

use serde::Serialize;
use tactotum_core::phone::{Link, Reach};
use tactotum_protocol::{Failure, PhoneCard};

use super::known::{Connection, Known};
use super::time::counted;

/// What surrounds the pages.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct View {
    /// The pages, in order.
    pub pages: Vec<Entry>,
    /// The service answers.
    pub connected: bool,
    /// We are looking for the service or starting it.
    pub looking: bool,
    /// What stands in the way of everything, the worst first.
    pub troubles: Vec<Trouble>,
    /// Nothing starts by itself.
    pub paused: bool,
    /// The words for changing that.
    pub pause: String,
    /// Something is being done.
    pub running: bool,
    /// How many steps have been done so far by what runs, for the sign.
    pub steps: usize,
    /// How many questions wait.
    pub waiting: usize,
    /// Under the mouse, at the icon next to the clock.
    pub tip: String,
}

/// A page.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Entry {
    pub key: &'static str,
    pub title: &'static str,
    /// How things stand there.
    pub note: String,
    /// How much waits there for the owner.
    pub waiting: usize,
}

/// Something that stands in the way.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Trouble {
    pub key: String,
    pub words: String,
    /// What the button beside it says. Empty: there is none.
    pub button: &'static str,
}

/// What surrounds the pages.
pub fn view(known: &Known) -> View {
    let running = known.live.first();
    let entry = |key, title, note| Entry { key, title, note, waiting: 0 };
    let tasks = known.tasks.as_ref().map(|tasks| match tasks.len() {
        0 => "None yet".into(),
        count => counted(count, "task", "tasks"),
    });
    let mut pages = vec![entry("today", "Today", String::new())];
    let _coming = [
        entry("tasks", "Tasks", tasks.unwrap_or_default()),
        entry("show", "Show me", showing(known)),
        entry("phone", "Phone", phone(known)),
        entry("notebooks", "Notebooks", String::new()),
        entry("settings", "Settings", String::new()),
    ];
    pages[0].waiting = known.questions.len();
    View {
        pages,
        connected: known.connection == Connection::Here,
        looking: known.connection == Connection::Looking,
        troubles: troubles(known),
        paused: known.paused,
        pause: if known.paused { "Go on" } else { "Pause everything" }.into(),
        running: running.is_some(),
        steps: running.map_or(0, |live| live.steps.len()),
        waiting: known.questions.len(),
        tip: tip(known),
    }
}

fn troubles(known: &Known) -> Vec<Trouble> {
    if let Connection::Unreachable(why) = &known.connection {
        return vec![Trouble { key: "service".into(), words: say(why), button: "Try again" }];
    }
    let others = known.problems.iter().enumerate();
    others.map(|(place, why)| Trouble { key: format!("{place}"), words: say(why), button: "" }).collect()
}

/// What happened and what to do, in one breath: two whole sentences, however they were written.
pub fn say(why: &Failure) -> String {
    let what = sentence(&why.what);
    match &why.hint {
        Some(hint) => format!("{what} {}", sentence(hint)),
        None => what,
    }
}

/// With a capital at the beginning and a full stop at the end.
fn sentence(words: &str) -> String {
    let words = words.trim();
    let mut letters = words.chars();
    let Some(first) = letters.next() else { return String::new() };
    let end = if words.ends_with(['.', '!', '?', '…', '”']) { "" } else { "." };
    first.to_uppercase().chain(letters).collect::<String>() + end
}

fn showing(known: &Known) -> String {
    let anybody = known.phones.iter().flatten().any(|card| card.showing);
    if anybody { "Watching you".into() } else { String::new() }
}

fn phone(known: &Known) -> String {
    let Some(phones) = &known.phones else { return String::new() };
    match phones.as_slice() {
        [] => "Not connected".into(),
        [card] => how_connected(card).into(),
        many => {
            let ready = many.iter().filter(|card| card.phone.reach == Reach::Ready).count();
            format!("{ready} of {} ready", many.len())
        }
    }
}

/// How a phone is reached, or why it is not.
pub fn how_connected(card: &PhoneCard) -> &'static str {
    match (card.phone.reach, card.phone.link) {
        (Reach::Ready, Link::Usb) => "Connected by cable",
        (Reach::Ready, Link::WifiPaired | Link::WifiPlain) => "Connected by Wi-Fi",
        (Reach::Ready, Link::Emulator) => "In this computer",
        (Reach::NotAllowedYet, _) => "Waits for your yes",
        (Reach::NoPermission, _) => "Not allowed by Linux",
        (Reach::Silent, _) => "Does not answer",
    }
}

fn tip(known: &Known) -> String {
    match &known.connection {
        Connection::Here => {}
        Connection::Looking => return "Tactotum is starting".into(),
        Connection::Unreachable(_) | Connection::Ended => return "Tactotum is not running".into(),
    }
    if !known.questions.is_empty() {
        return "Tactotum has a question for you".into();
    }
    if let Some(live) = known.live.first() {
        return format!("Tactotum is working on “{}”", live.run.title);
    }
    if known.paused {
        return "Tactotum is paused".into();
    }
    match known.upcoming.iter().flatten().find(|due| !due.skipped) {
        Some(due) => format!("Next, {}: {}", known.now.when(due.at), due.title),
        None => "Tactotum: nothing to do".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_stands_in_the_way_of_everything_comes_alone() {
        let failure = |what: &str| Failure { what: what.into(), hint: Some("do this".into()) };
        let mut known = Known { problems: vec![failure("No adb")], ..Known::default() };
        known.connection = Connection::Unreachable(failure("Nobody is there."));
        let troubles = view(&known).troubles;
        assert_eq!(troubles.len(), 1, "without a service nothing else is known to be true");
        assert_eq!(troubles[0].words, "Nobody is there. Do this.");
        known.connection = Connection::Here;
        assert_eq!(view(&known).troubles[0].words, "No adb. Do this.");
    }
}
