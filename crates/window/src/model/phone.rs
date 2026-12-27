//! The phone: how it is reached, what it is doing, touching it by hand, and the code that unlocks it.

use serde::Serialize;
use tactotum_core::gesture::{Direction, Gesture, Key, Target};
use tactotum_core::phone::{Link, Presence, Reach};
use tactotum_core::screen::{Point, Size};
use tactotum_protocol::{NearbyPhone, PhoneCard, Secret, UnlockCode};

use super::known::Known;
use super::shell::how_connected;
use super::time::lasts;

/// A finger that stays this long holds something, in milliseconds.
const HOLDS: i32 = 500;
/// A finger that moves less than this share of the glass has not moved.
const TREMBLES: f64 = 0.012;

/// What only this page knows.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Asked {
    /// The phone that is looked at. Empty: the first one.
    pub chosen: String,
    /// What it is doing, as far as we have heard.
    pub presence: Option<Presence>,
    /// Phones in the Wi-Fi. `None`: nobody has looked yet.
    pub nearby: Option<Vec<NearbyPhone>>,
    /// Something is on its way: `pairing`, `connecting`, `looking`, `unlocking`, `keeping`.
    pub busy: String,
    /// What came of the last thing that was tried, and whether it was good.
    pub said: String,
    pub good: bool,
}

/// What the page shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct View {
    pub loaded: bool,
    pub phones: Vec<Line>,
    /// The phone that is looked at. Empty: there is none.
    pub phone: String,
    pub name: String,
    /// `Connected by cable, Android 16`
    pub how: String,
    /// It can be used.
    pub ready: bool,
    /// Why not, and what to do.
    pub trouble: String,
    /// What it is doing, in a sentence.
    pub state: String,
    /// Why its glass is dark, and what to do. Empty if it is not.
    pub asleep: &'static str,
    pub limits: Vec<String>,
    pub wifi: bool,
    pub code: Code,
    pub nearby: Vec<Near>,
    /// Somebody has looked for phones, and there are none.
    pub nobody: bool,
    pub busy: String,
    pub said: String,
    pub good: bool,
}

/// One of several phones.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Line {
    pub key: String,
    pub words: String,
}

/// A phone in the Wi-Fi.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Near {
    pub key: String,
    pub name: String,
    pub address: String,
    pub pairing: bool,
}

/// How things stand with the code that unlocks it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Code {
    /// There is one.
    pub kept: bool,
    /// One could be kept.
    pub possible: bool,
    pub words: String,
}

/// The page.
pub fn view(known: &Known, asked: &Asked) -> View {
    let phones = known.phones.as_deref().unwrap_or_default();
    let card = phones.iter().find(|card| card.phone.id.0 == asked.chosen).or_else(|| phones.first());
    let ready = card.is_some_and(|card| card.phone.reach == Reach::Ready);
    View {
        loaded: known.phones.is_some(),
        phones: phones.iter().map(|card| Line { key: card.phone.id.0.clone(), words: name(card) }).collect(),
        phone: card.map(|card| card.phone.id.0.clone()).unwrap_or_default(),
        name: card.map(name).unwrap_or_default(),
        how: card.map(how).unwrap_or_default(),
        ready,
        trouble: card.map(|card| trouble(card.phone.reach)).unwrap_or_default().into(),
        state: asked.presence.filter(|_| ready).map(|presence| state(&presence)).unwrap_or_default(),
        asleep: match asked.presence.filter(|_| ready) {
            Some(presence) if !presence.awake => "It is asleep. Wake it to see something.",
            _ => "",
        },
        limits: card.map(|card| card.limits.clone()).unwrap_or_default(),
        wifi: card.is_some_and(|card| matches!(card.phone.link, Link::WifiPaired | Link::WifiPlain)),
        code: card.map(|card| code(card, known)).unwrap_or_default(),
        nearby: near(asked),
        nobody: asked.nearby.as_ref().is_some_and(Vec::is_empty) && asked.busy != "looking",
        busy: asked.busy.clone(),
        said: asked.said.clone(),
        good: asked.good,
    }
}

fn name(card: &PhoneCard) -> String {
    if card.phone.name.is_empty() { "A phone".into() } else { card.phone.name.clone() }
}

fn how(card: &PhoneCard) -> String {
    let how = how_connected(card);
    if card.phone.android.is_empty() { how.into() } else { format!("{how}, Android {}", card.phone.android) }
}

fn trouble(reach: Reach) -> &'static str {
    match reach {
        Reach::Ready => "",
        Reach::NotAllowedYet => {
            "The phone is asking whether this computer may use it. Unlock it, tick “Always allow from this computer”, \
             and tap “Allow”. If there is no question, unplug the cable and plug it in again."
        }
        Reach::NoPermission => {
            "Linux does not let Tactotum use the cable. Install the package android-udev-rules or, on Debian and \
             Ubuntu, android-sdk-platform-tools-common, and plug the phone in again."
        }
        Reach::Silent => {
            "The phone is there but does not answer. Unplug the cable and plug it in again; if that does not help, \
             restart the phone."
        }
    }
}

fn state(presence: &Presence) -> String {
    let screen = match (presence.in_call, presence.locked, presence.awake) {
        (true, ..) => "Somebody is on the phone",
        (_, true, true) => "Awake and locked",
        (_, true, false) => "Asleep and locked",
        (_, false, true) => "Awake and unlocked",
        (_, false, false) => "Asleep, but not locked",
    };
    let power = if presence.charging { ", charging" } else { "" };
    let idle = match presence.idle_seconds {
        Some(seconds) if seconds < 60 => " Somebody has just touched it.".into(),
        Some(seconds) => format!(" Nobody has touched it for {}.", lasts(seconds / 60 * 60)),
        None => String::new(),
    };
    format!("{screen}. Battery {} %{power}.{idle}", presence.battery)
}

fn code(card: &PhoneCard, known: &Known) -> Code {
    let keyring = known.settings.as_ref().is_none_or(|card| card.keyring);
    let words = if card.has_code {
        "There is a code in the keyring. Tactotum unlocks the phone with it, and locks it again afterwards."
    } else if !keyring {
        "This desktop has no keyring, and without one no code is kept. Let the phone stay unlocked where you trust it, \
         or unlock it yourself: a task waits for that."
    } else if card.phone.link == Link::WifiPlain {
        "This Wi-Fi connection is not encrypted, so no code is sent over it. Pair the phone, or use the cable."
    } else {
        "There is no code. Tasks can only run while the phone is unlocked, or stays unlocked by itself."
    };
    Code { kept: card.has_code, possible: keyring && card.phone.link != Link::WifiPlain, words: words.into() }
}

fn near(asked: &Asked) -> Vec<Near> {
    let nearby = asked.nearby.iter().flatten();
    nearby
        .map(|phone| Near {
            key: phone.address.clone(),
            name: if phone.name.is_empty() { phone.address.clone() } else { phone.name.clone() },
            address: phone.address.clone(),
            pairing: phone.pairing,
        })
        .collect()
}

/// What somebody types to unlock a phone, or why that cannot be it.
pub fn unlock_code(kind: &str, typed: String) -> Result<UnlockCode, &'static str> {
    match kind {
        "pin" if typed.len() < 4 || !typed.bytes().all(|digit| digit.is_ascii_digit()) => {
            Err("A PIN has at least four digits, and nothing else.")
        }
        "pin" => Ok(UnlockCode::Pin(Secret(typed))),
        "pattern" if !is_pattern(&typed) => Err(
            "A pattern has at least four dots, each of them once. They are counted from 1 to 9, row by row.",
        ),
        "pattern" => Ok(UnlockCode::Pattern(Secret(typed))),
        _ if typed.chars().count() < 4 => Err("A password has at least four characters."),
        _ => Ok(UnlockCode::Password(Secret(typed))),
    }
}

fn is_pattern(typed: &str) -> bool {
    let dots = typed.as_bytes();
    let known = dots.iter().all(|dot| (b'1'..=b'9').contains(dot));
    known && dots.len() >= 4 && dots.iter().enumerate().all(|(place, dot)| !dots[..place].contains(dot))
}

/// Where a finger came down, where it left, both as shares of the glass, and how long it stayed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stroke {
    pub from: (f64, f64),
    pub to: (f64, f64),
    pub millis: i32,
}

/// What a finger, or a mouse, has done on the glass. `lying` is whether the picture is wider than it is high.
pub fn gesture(stroke: Stroke, screen: Size, lying: bool) -> Gesture {
    let screen = if lying == (screen.width > screen.height) {
        screen
    } else {
        Size { width: screen.height, height: screen.width }
    };
    let place = |(x, y): (f64, f64)| {
        let on = |share: f64, of: i32| ((share * f64::from(of)) as i32).clamp(0, (of - 1).max(0));
        Point { x: on(x, screen.width), y: on(y, screen.height) }
    };
    let (from, to) = (place(stroke.from), place(stroke.to));
    let still =
        (stroke.from.0 - stroke.to.0).abs() < TREMBLES && (stroke.from.1 - stroke.to.1).abs() < TREMBLES;
    match (still, stroke.millis) {
        (true, HOLDS..) => Gesture::Hold(Target::Point(from)),
        (true, _) => Gesture::Tap(Target::Point(from)),
        (false, millis) => Gesture::Swipe { from, to, millis: millis.clamp(60, 3000).unsigned_abs() },
    }
}

/// The keys under the picture, and those of the keyboard that no letter stands for.
pub fn key(name: &str) -> Option<Gesture> {
    let scroll = |direction| Some(Gesture::Scroll { target: None, direction });
    let key = match name {
        "back" => Key::Back,
        "home" => Key::Home,
        "recents" => Key::Recents,
        "enter" => Key::Enter,
        "backspace" => Key::Backspace,
        "notifications" => Key::Notifications,
        "louder" => Key::VolumeUp,
        "softer" => Key::VolumeDown,
        "up" => return scroll(Direction::Up),
        "down" => return scroll(Direction::Down),
        _ => return None,
    };
    Some(Gesture::Press(key))
}

/// Letters that were typed.
pub fn typed(text: String) -> Gesture {
    Gesture::Write { target: None, text, replace: false }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Size = Size { width: 1080, height: 2400 };

    fn stroke(from: (f64, f64), to: (f64, f64), millis: i32) -> Gesture {
        gesture(Stroke { from, to, millis }, SCREEN, false)
    }

    #[test]
    fn a_finger_taps_holds_or_swipes() {
        let middle = Point { x: 540, y: 1200 };
        assert_eq!(stroke((0.5, 0.5), (0.505, 0.5), 90), Gesture::Tap(Target::Point(middle)));
        assert_eq!(stroke((0.5, 0.5), (0.5, 0.5), 700), Gesture::Hold(Target::Point(middle)));
        let up = stroke((0.5, 0.5), (0.5, 0.1), 5);
        assert_eq!(up, Gesture::Swipe { from: middle, to: Point { x: 540, y: 240 }, millis: 60 });
    }

    #[test]
    fn a_finger_that_leaves_the_glass_stays_on_the_screen() {
        assert_eq!(
            stroke((0.5, 0.5), (1.4, -0.2), 200),
            Gesture::Swipe { from: Point { x: 540, y: 1200 }, to: Point { x: 1079, y: 0 }, millis: 200 }
        );
    }

    #[test]
    fn a_phone_that_was_turned_meanwhile_is_touched_in_the_right_place() {
        let tap = gesture(Stroke { from: (0.5, 0.5), to: (0.5, 0.5), millis: 50 }, SCREEN, true);
        assert_eq!(tap, Gesture::Tap(Target::Point(Point { x: 1200, y: 540 })));
    }

    #[test]
    fn only_what_can_be_a_code_is_taken_for_one() {
        let code = |kind, typed: &str| unlock_code(kind, typed.to_owned());
        assert!(code("pin", "0412").is_ok());
        assert!(code("pin", "041").is_err());
        assert!(code("pin", "٠٤١٢").is_err(), "a phone has other keys for these");
        assert!(code("pattern", "1478").is_ok());
        assert!(code("pattern", "1474").is_err());
        assert!(code("pattern", "14780").is_err());
        assert!(code("password", "ünï7").is_ok());
        assert!(!format!("{:?}", code("password", "very secret")).contains("secret"));
    }

    #[test]
    fn what_a_phone_does_is_said_in_a_sentence() {
        let presence = Presence {
            locked: true,
            battery: 81,
            charging: true,
            idle_seconds: Some(2410),
            ..Presence::default()
        };
        assert_eq!(
            state(&presence),
            "Asleep and locked. Battery 81 %, charging. Nobody has touched it for 40 minutes."
        );
    }
}
