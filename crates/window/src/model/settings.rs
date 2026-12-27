//! What the owner has decided for all tasks.

use std::collections::BTreeMap;

use serde::Serialize;
use tactotum_core::settings::{Settings, Theme};
use tactotum_protocol::{AppCard, Finding, Health, ModelCard};

use super::bounds::{Bounds, bounds};
use super::known::Known;
use super::models::{Models, models};
use super::shell::sentence;
use super::time::{counted, lasts};

/// What only this page knows.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Asked {
    /// Which models each service has, or why it does not say.
    pub models: BTreeMap<String, Result<Vec<ModelCard>, String>>,
    /// The apps on the phone.
    pub apps: Vec<AppCard>,
    /// What came of trying a model, by `service/model`, and whether it was good.
    pub tried: BTreeMap<String, (String, bool)>,
    /// The one that is being tried.
    pub trying: String,
    /// The set that is looked at. Empty: the usual one.
    pub set: String,
    /// How much memory this computer has, in bytes.
    pub memory: Option<u64>,
    /// Somebody looks whether everything is there, and what they have found.
    pub examining: bool,
    pub findings: Vec<Finding>,
}

/// What the page shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct View {
    pub loaded: bool,
    pub models: Models,
    pub items: Vec<Item>,
    pub bounds: Bounds,
    pub theme: &'static str,
    pub keyring: bool,
    pub folder: String,
    pub films: String,
    pub examining: bool,
    pub findings: Vec<Found>,
}

/// Something that is there, or is not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Found {
    pub key: String,
    /// The sign: `done`, `out` or `failed`.
    pub touched: &'static str,
    pub what: String,
    pub advice: String,
}

/// Something to choose.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Choice {
    pub key: String,
    pub words: String,
}

/// One thing that can be set.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Item {
    pub key: &'static str,
    pub group: &'static str,
    pub title: &'static str,
    pub note: String,
    /// `switch` or `number`
    pub kind: &'static str,
    pub on: bool,
    pub number: u32,
    pub words: String,
    pub from: u32,
    pub to: u32,
    pub by: u32,
}

/// The page.
pub fn view(known: &Known, asked: &Asked) -> View {
    let settings = known.settings();
    let card = known.settings.as_ref();
    View {
        loaded: card.is_some(),
        models: models(&settings, card.map(|card| card.keys.as_slice()).unwrap_or_default(), asked),
        items: items(&settings),
        bounds: bounds(&settings, &asked.apps),
        theme: match settings.theme {
            Theme::System => "system",
            Theme::Light => "light",
            Theme::Dark => "dark",
        },
        keyring: card.is_none_or(|card| card.keyring),
        folder: card.map(|card| card.tasks_folder.clone()).unwrap_or_default(),
        films: card.map(|card| size(card.films_bytes)).unwrap_or_default(),
        examining: asked.examining,
        findings: asked.findings.iter().enumerate().map(|(place, found)| found_out(place, found)).collect(),
    }
}

fn found_out(place: usize, finding: &Finding) -> Found {
    Found {
        key: format!("{place}"),
        touched: match finding.health {
            Health::Good => "done",
            Health::Fair => "out",
            Health::Bad => "failed",
        },
        what: sentence(&finding.what),
        advice: finding.advice.as_deref().map(sentence).unwrap_or_default(),
    }
}

/// Tasks have a time, but nobody starts Tactotum when the computer has been restarted.
pub fn sleeps_after_a_restart() -> Finding {
    Finding {
        what: "After a restart of this computer nothing is done until you open Tactotum".into(),
        health: Health::Fair,
        advice: Some("Switch on “Start together with the desktop”, under “This window”".into()),
    }
}

/// `214 MB`
pub fn size(bytes: u64) -> String {
    match bytes {
        0 => "nothing yet".into(),
        1..1_000_000 => format!("{} KB", bytes.div_ceil(1000)),
        1_000_000..1_000_000_000 => format!("{} MB", bytes / 1_000_000),
        _ => format!("{:.1} GB", bytes as f64 / 1e9),
    }
}

#[allow(clippy::too_many_lines)] // A table, one entry after the other.
fn items(settings: &Settings) -> Vec<Item> {
    let number = |key, group, title, note: &str, number: u32, words: String, (from, to, by)| Item {
        key,
        group,
        title,
        note: note.into(),
        kind: "number",
        on: false,
        number,
        words,
        from,
        to,
        by,
    };
    let switch = |key, group, title, note: &str, on| Item {
        key,
        group,
        title,
        note: note.into(),
        kind: "switch",
        on,
        number: 0,
        words: String::new(),
        from: 0,
        to: 0,
        by: 0,
    };
    let minutes = |count: u32| if count == 0 { "Never".into() } else { lasts(u64::from(count) * 60) };
    vec![
        number(
            "notice_minutes",
            "notices",
            "Tell me before a task begins",
            "In the notice a task can be put off or left out.",
            settings.notice_minutes,
            minutes(settings.notice_minutes),
            (0, 60, 1),
        ),
        switch(
            "notice_on_phone",
            "notices",
            "On the phone too",
            "The phone shows the notice as well, for when you are holding it.",
            settings.notice_on_phone,
        ),
        number(
            "later_minutes",
            "notices",
            "“Later” means",
            "By how much a task is put off.",
            settings.later_minutes,
            minutes(settings.later_minutes),
            (5, 240, 5),
        ),
        number(
            "late_minutes",
            "notices",
            "Make up for what was missed",
            "If the laptop was asleep or the phone was away, a task is done afterwards, if it is not later than this.",
            settings.late_minutes,
            minutes(settings.late_minutes),
            (0, 720, 30),
        ),
        switch(
            "wake_computer",
            "notices",
            "Wake this computer for a task",
            "Off at first, because a laptop in a bag should not wake up. It needs the service of systemd: “tactotum \
             service install”.",
            settings.wake_computer,
        ),
        number(
            "in_use_seconds",
            "phone",
            "Somebody is using the phone",
            "If it was touched within this time. Tasks wait then, unless they are told otherwise.",
            settings.in_use_seconds,
            lasts(settings.in_use_seconds.into()),
            (10, 600, 10),
        ),
        switch(
            "keep_dark",
            "phone",
            "Keep the screen dark",
            "While a task runs, the phone's own screen stays black. The film shows everything all the same.",
            settings.keep_dark,
        ),
        switch(
            "lock_after",
            "phone",
            "Lock it again",
            "After a task the phone is locked, if it was locked before.",
            settings.lock_after,
        ),
        number(
            "keep_days",
            "keeping",
            "Throw films and pictures away after",
            "What you have marked with “Keep it” stays.",
            settings.keep_days,
            counted(settings.keep_days as usize, "day", "days"),
            (1, 90, 1),
        ),
        switch(
            "film_sound",
            "keeping",
            "Films with sound",
            "Records what the phone plays. The phone itself is silent meanwhile.",
            settings.film_sound,
        ),
    ]
}

/// Changes a number.
pub fn set_number(settings: &mut Settings, key: &str, number: u32) {
    let Some(item) = items(settings).into_iter().find(|item| item.key == key) else { return };
    let number = number.clamp(item.from, item.to);
    match key {
        "notice_minutes" => settings.notice_minutes = number,
        "later_minutes" => settings.later_minutes = number,
        "late_minutes" => settings.late_minutes = number,
        "in_use_seconds" => settings.in_use_seconds = number,
        "keep_days" => settings.keep_days = number,
        _ => {}
    }
}

/// Changes a switch.
pub fn set_switch(settings: &mut Settings, key: &str, on: bool) {
    match key {
        "notice_on_phone" => settings.notice_on_phone = on,
        "wake_computer" => settings.wake_computer = on,
        "keep_dark" => settings.keep_dark = on,
        "lock_after" => settings.lock_after = on,
        "film_sound" => settings.film_sound = on,
        "only_this_computer" => settings.only_this_computer = on,
        _ => {}
    }
}

/// Light, dark, or as the desktop has it.
pub fn set_theme(settings: &mut Settings, theme: &str) {
    settings.theme = match theme {
        "light" => Theme::Light,
        "dark" => Theme::Dark,
        _ => Theme::System,
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_stay_within_reason() {
        let mut settings = Settings::default();
        set_number(&mut settings, "keep_days", 0);
        assert_eq!(settings.keep_days, 1);
        set_number(&mut settings, "notice_minutes", 0);
        let notice = items(&settings).remove(0);
        assert_eq!(notice.words, "Never");
    }
}
