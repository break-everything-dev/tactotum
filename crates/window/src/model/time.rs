//! Times and durations, in words.

use jiff::Timestamp;
use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;

/// The present, as the whole window sees it. It moves on once a minute, or once a second while something runs.
#[derive(Debug, Clone, PartialEq)]
pub struct Now {
    /// When it is.
    pub at: Timestamp,
    /// Where it is.
    pub zone: TimeZone,
}

impl Default for Now {
    fn default() -> Self {
        Self { at: Timestamp::UNIX_EPOCH, zone: TimeZone::UTC }
    }
}

impl Now {
    /// What the clock on the wall says.
    pub fn wall(&self) -> DateTime {
        self.zone.to_datetime(self.at)
    }

    /// Which day it is.
    pub fn today(&self) -> Date {
        self.wall().date()
    }

    /// Which day a moment belongs to.
    pub fn day_of(&self, at: Timestamp) -> Date {
        self.zone.to_datetime(at).date()
    }

    /// `07:30`
    pub fn clock(&self, at: Timestamp) -> String {
        self.zone.to_datetime(at).strftime("%H:%M").to_string()
    }

    /// `Sunday, 27 December`
    pub fn date(&self) -> String {
        self.wall().strftime("%A, %-d %B").to_string()
    }

    /// `Today`, `Yesterday`, `Tomorrow`, `Tuesday`, `Tuesday, 12 January`, `12 January 2025`.
    pub fn day(&self, at: Timestamp) -> String {
        let (day, today) = (self.day_of(at), self.today());
        let away = (day - today).get_days();
        match away {
            0 => "Today".into(),
            1 => "Tomorrow".into(),
            -1 => "Yesterday".into(),
            2..=6 => day.strftime("%A").to_string(),
            _ if day.year() == today.year() || (0..200).contains(&away) => {
                day.strftime("%A, %-d %B").to_string()
            }
            _ => day.strftime("%-d %B %Y").to_string(),
        }
    }

    /// The same in the middle of a sentence: `today at 07:30`, `on Tuesday, 12 January at 07:30`.
    pub fn when(&self, at: Timestamp) -> String {
        let day = self.day(at);
        let day = match day.as_str() {
            "Today" | "Tomorrow" | "Yesterday" => day.to_lowercase(),
            _ => format!("on {day}"),
        };
        format!("{day} at {}", self.clock(at))
    }

    /// The beginning of a day is a day and not a time: `Monday, 4 January`, but `tomorrow at 07:30`.
    pub fn moment(&self, at: Timestamp) -> String {
        let day = self.day(at);
        if self.zone.to_datetime(at).time() != jiff::civil::Time::midnight() {
            return self.when(at);
        }
        if matches!(day.as_str(), "Today" | "Tomorrow") { day.to_lowercase() } else { day }
    }

    /// `In 13 minutes`, if that is soon enough to count.
    pub fn countdown(&self, at: Timestamp) -> Option<String> {
        let seconds = at.as_second() - self.at.as_second();
        match seconds {
            ..=0 => Some("Any moment now".into()),
            1..=59 => Some("In less than a minute".into()),
            60..=119 => Some("In one minute".into()),
            120..=3659 => Some(format!("In {} minutes", seconds / 60)),
            _ => None,
        }
    }

    /// `21 seconds ago`, `just now`
    pub fn ago(&self, at: Timestamp) -> String {
        match self.at.as_second() - at.as_second() {
            ..=1 => "just now".into(),
            seconds => format!("{} ago", lasts(seconds.unsigned_abs())),
        }
    }
}

/// `14 seconds`, `2 min 5 s`, `1 h 4 min`
pub fn lasts(seconds: u64) -> String {
    match seconds {
        0 => "under a second".into(),
        1 => "1 second".into(),
        2..=59 => format!("{seconds} seconds"),
        60..=3599 if seconds.is_multiple_of(60) => {
            let minutes = seconds / 60;
            if minutes == 1 { "1 minute".into() } else { format!("{minutes} minutes") }
        }
        60..=3599 => format!("{} min {} s", seconds / 60, seconds % 60),
        3600..3660 => "1 hour".into(),
        _ if seconds % 3600 < 60 => format!("{} hours", seconds / 3600),
        _ => format!("{} h {} min", seconds / 3600, seconds % 3600 / 60),
    }
}

/// How long something short took, which counts here: `0.4 s`, `12 s`.
pub fn moment(millis: u64) -> String {
    if millis < 10_000 { format!("{:.1} s", millis as f64 / 1000.0) } else { format!("{} s", millis / 1000) }
}

/// Small numbers as words, for sentences: `Four`.
pub fn number(count: usize) -> String {
    const WORDS: [&str; 13] = [
        "No", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten", "Eleven",
        "Twelve",
    ];
    WORDS.get(count).map_or_else(|| count.to_string(), |word| (*word).to_owned())
}

/// `one task`, `3 tasks`: a number with what is counted.
pub fn counted(count: usize, one: &str, many: &str) -> String {
    if count == 1 { format!("1 {one}") } else { format!("{count} {many}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> Now {
        Now { at: "2026-12-27T10:32:20Z".parse().unwrap(), zone: TimeZone::get("Europe/Paris").unwrap() }
    }

    fn at(when: &str) -> Timestamp {
        when.parse().unwrap()
    }

    #[test]
    fn days_are_called_as_people_call_them() {
        let now = now();
        assert_eq!(now.date(), "Sunday, 27 December");
        assert_eq!(now.when(at("2026-12-27T18:00:00Z")), "today at 19:00");
        assert_eq!(now.when(at("2026-12-28T06:30:00Z")), "tomorrow at 07:30");
        assert_eq!(now.when(at("2026-12-30T06:30:00Z")), "on Wednesday at 07:30");
        assert_eq!(now.when(at("2027-01-12T06:30:00Z")), "on Tuesday, 12 January at 07:30");
        assert_eq!(now.when(at("2025-06-01T06:30:00Z")), "on 1 June 2025 at 08:30");
        assert_eq!(
            now.day(at("2026-12-26T23:30:00Z")),
            "Today",
            "the owner's midnight counts, not that of UTC"
        );
    }

    #[test]
    fn the_countdown_speaks_only_when_it_is_near() {
        let now = now();
        assert_eq!(now.countdown(at("2026-12-27T10:45:20Z")).unwrap(), "In 13 minutes");
        assert_eq!(now.countdown(at("2026-12-27T10:32:50Z")).unwrap(), "In less than a minute");
        assert_eq!(now.countdown(at("2026-12-27T10:32:00Z")).unwrap(), "Any moment now");
        assert_eq!(now.countdown(at("2026-12-27T19:00:00Z")), None);
    }

    #[test]
    fn durations_are_as_exact_as_anybody_cares() {
        assert_eq!(lasts(14), "14 seconds");
        assert_eq!(lasts(120), "2 minutes");
        assert_eq!(lasts(125), "2 min 5 s");
        assert_eq!(lasts(3860), "1 h 4 min");
        assert_eq!(lasts(3600), "1 hour");
        assert_eq!(lasts(7200), "2 hours");
        assert_eq!(moment(430), "0.4 s");
        assert_eq!(moment(12_300), "12 s");
    }
}
