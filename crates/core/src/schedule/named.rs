//! A day or a time that somebody names once: to leave something out then, or to pause until then.

use jiff::{SignedDuration, civil::Date, civil::DateTime, tz::TimeZone};

use super::{Misunderstood, read};

/// What was named.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Named {
    /// A day as a whole: `tomorrow`, `friday`, `28 December`. Today, if it is one of the days that are meant.
    Day(Date),
    /// A time that comes: `18:00`, `friday at 7:30`, `in 2 hours`.
    Time(DateTime),
}

/// Reads a day or a time in the words of a schedule. What comes again and again means the next time.
pub fn read_named(text: &str, now: DateTime) -> Result<Named, Misunderstood> {
    let understood = read(text, now)?;
    let is_day = understood.notes.iter().any(|note| note.starts_with("No time was given, so it is 09:00"));
    let from = if is_day { now.date().to_datetime(jiff::civil::Time::midnight()) } else { now };
    // On the wall, where there are no zones.
    let wall = TimeZone::UTC;
    let over = || Misunderstood::new("This is over already.", "Name a day or a time that is still to come.");
    let after = wall.to_timestamp(from).map_err(|_| over())? - SignedDuration::from_secs(i64::from(is_day));
    let next = understood.schedule.after(after, &wall).next().ok_or_else(over)?;
    let next = wall.to_datetime(next);
    Ok(if is_day { Named::Day(next.date()) } else { Named::Time(next) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_is_a_day_and_a_time_is_a_time() {
        // A Sunday.
        let now: DateTime = "2026-12-27T19:00".parse().unwrap();
        let day = |text| match read_named(text, now) {
            Ok(Named::Day(day)) => day.to_string(),
            other => panic!("{text}: {other:?}"),
        };
        for (text, expected) in [
            ("today", "2026-12-27"),
            ("sunday", "2026-12-27"),
            ("tomorrow", "2026-12-28"),
            ("friday", "2027-01-01"),
            ("28 December", "2026-12-28"),
            ("2027-02-03", "2027-02-03"),
            ("in 3 days", "2026-12-30"),
        ] {
            assert_eq!(day(text), expected, "{text}");
        }
        for (text, expected) in [
            ("18:00", "2026-12-28T18:00:00"),
            ("22:30", "2026-12-27T22:30:00"),
            ("friday at 7:30", "2027-01-01T07:30:00"),
            ("in 2 hours", "2026-12-27T21:00:00"),
            ("tomorrow at 00:00", "2026-12-28T00:00:00"),
            ("tomorrow morning", "2026-12-28T08:00:00"),
        ] {
            assert_eq!(read_named(text, now), Ok(Named::Time(expected.parse().unwrap())), "{text}");
        }
        for text in ["yesterday", "today at 7:30 am", "26 December 2026", "when it rains", ""] {
            assert!(read_named(text, now).is_err(), "{text}");
        }
    }
}
