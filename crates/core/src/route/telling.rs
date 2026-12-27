//! A route in words for people.

use super::{Looks, Route, RouteDeed, RouteStep};
use crate::{
    gesture::{Direction, Key},
    words::quoted,
};

impl Route {
    /// The steps, one sentence each.
    pub fn in_words(&self) -> Vec<String> {
        self.steps.iter().map(RouteStep::in_words).collect()
    }

    /// The first app that it opens.
    pub fn package(&self) -> Option<&str> {
        self.steps.iter().find_map(|step| match &step.deed {
            RouteDeed::Open { package, .. } => Some(package.as_str()),
            _ => None,
        })
    }
}

impl RouteStep {
    /// Such as `Tap “Play”`.
    pub fn in_words(&self) -> String {
        let mut words = self.deed.in_words();
        if self.now_and_then {
            words.push_str(", if it is there");
        }
        if self.judgement {
            words.push_str(", or whatever fits that day");
        }
        words
    }
}

impl RouteDeed {
    /// Such as `Tap “Play”`.
    pub fn in_words(&self) -> String {
        match self {
            Self::Nothing => "Do nothing".into(),
            Self::Open { label, package } => {
                format!("Open {}", if label.is_empty() { package } else { label })
            }
            Self::Tap(looks) => format!("Tap {}", thing(looks)),
            Self::DoubleTap(looks) => format!("Tap twice on {}", thing(looks)),
            Self::Hold(looks) => format!("Hold {}", thing(looks)),
            Self::Write { field, text, .. } => {
                let into = field.called();
                let into = if into.is_empty() { String::new() } else { format!(" into {}", quoted(into)) };
                format!("Write {}{into}", quoted(text))
            }
            Self::Scroll { direction, .. } => format!("Scroll {}", way(*direction)),
            Self::Swipe { .. } => "Swipe".into(),
            Self::Press(key) => format!("Press {}", key_name(*key)),
        }
    }
}

fn thing(looks: &Looks) -> String {
    if !looks.seen_as.is_empty() {
        return looks.seen_as.clone();
    }
    match looks.called() {
        "" => {
            let name = looks.name.rsplit('/').next().unwrap_or_default().replace('_', " ");
            if name.is_empty() { "something without a name".into() } else { quoted(&name) }
        }
        called => quoted(called),
    }
}

/// `down`
pub const fn way(direction: Direction) -> &'static str {
    match direction {
        Direction::Up => "up",
        Direction::Down => "down",
        Direction::Left => "left",
        Direction::Right => "right",
    }
}

/// What people call a key.
pub const fn key_name(key: Key) -> &'static str {
    match key {
        Key::Back => "back",
        Key::Home => "home",
        Key::Recents => "recent apps",
        Key::Enter => "enter",
        Key::Backspace => "backspace",
        Key::Notifications => "notifications",
        Key::QuickSettings => "quick settings",
        Key::VolumeUp => "louder",
        Key::VolumeDown => "softer",
        Key::PlayPause => "play or pause",
    }
}
