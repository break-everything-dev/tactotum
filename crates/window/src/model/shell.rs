//! What surrounds the pages: where one can go, what stands in the way, and the icon next to the clock.

use jiff::{Timestamp, ToSpan as _};
use serde::Serialize;
use tactotum_core::phone::{Link, Reach};
use tactotum_protocol::{Failure, PhoneCard};

use super::known::{Connection, Known};
use super::time::{Now, counted};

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
    /// How long that lasts, in a few words.
    pub paused_until: String,
    /// The first days on which it could end, for whoever wants to pause for so many days.
    pub pause_days: Vec<String>,
    /// Something is being done.
    pub running: bool,
    /// What it is, for the button that stops it.
    pub stops: Vec<Stop>,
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

/// Something that is being done and can be stopped.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Stop {
    /// The run.
    pub key: String,
    pub title: String,
}

/// Something that stands in the way.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Trouble {
    pub key: String,
    pub words: String,
    /// What the button beside it says. Empty: there is none.
    pub button: &'static str,
}

/// The longest pause with an end, in days.
pub const PAUSE: u32 = 60;

/// When a pause of so many days is over: with the first minute of the day after them.
pub fn pause_end(now: &Now, days: u32) -> Timestamp {
    let day = now.today().saturating_add(i64::from(days.clamp(1, PAUSE)).days());
    now.zone.to_ambiguous_timestamp(day.at(0, 0, 0, 0)).compatible().unwrap_or(now.at)
}

/// What surrounds the pages.
pub fn view(known: &Known) -> View {
    let running = known.live.first();
    let entry = |key, title, note| Entry { key, title, note, waiting: 0 };
    let tasks = known.tasks.as_ref().map(|tasks| match tasks.len() {
        0 => "None yet".into(),
        count => counted(count, "task", "tasks"),
    });
    let mut pages = vec![
        entry("today", "Today", String::new()),
        entry("tasks", "Tasks", tasks.unwrap_or_default()),
        entry("show", "Teach it", showing(known)),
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
        paused_until: match known.paused_until.filter(|_| known.paused) {
            Some(until) => format!("Paused until {}", known.now.moment(until)),
            None if known.paused => "Everything is paused".into(),
            None => String::new(),
        },
        pause_days: (1..=PAUSE).map(|days| known.now.moment(pause_end(&known.now, days))).collect(),
        running: running.is_some(),
        stops: known
            .live
            .iter()
            .map(|live| Stop { key: live.run.id.0.clone(), title: live.run.title.clone() })
            .collect(),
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
pub fn sentence(words: &str) -> String {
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
        return match known.paused_until {
            Some(until) => format!("Tactotum is paused until {}", known.now.moment(until)),
            None => "Tactotum is paused".into(),
        };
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

    #[test]
    fn a_pause_of_some_days_ends_when_the_day_after_them_begins() {
        let now = Now { at: "2026-12-27T22:32:00Z".parse().unwrap(), ..Now::default() };
        assert_eq!(pause_end(&now, 1).to_string(), "2026-12-28T00:00:00Z");
        assert_eq!(pause_end(&now, 8).to_string(), "2027-01-04T00:00:00Z");
        let mut known = Known { now, paused: true, ..Known::default() };
        known.paused_until = Some(pause_end(&known.now, 8));
        let page = view(&known);
        assert_eq!(page.paused_until, "Paused until Monday, 4 January");
        assert_eq!(page.pause_days[0], "tomorrow");
        assert_eq!(page.pause_days[7], "Monday, 4 January");
    }
}
