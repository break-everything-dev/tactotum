//! When a task is due, in plain English.
//!
//! [`read`] understands what people write, such as `weekdays at 8` or `every other Tuesday at noon`, without
//! a model. What comes out is a small [`Schedule`] that can say itself in one sentence of ours and lists the
//! times at which it is due. Reading that sentence gives the same schedule again, whenever it is read, so
//! it is what gets kept.
//!
//! What can be understood in several ways is read in the most likely one, and [`Understood::notes`] says which
//! that was and what else it could have been. What cannot be understood is said to be so, never guessed.
//!
//! ```
//! use jiff::civil::date;
//! use tactotum_core::schedule;
//!
//! let now = date(2026, 12, 27).at(10, 0, 0, 0);
//! let understood = schedule::read("weekdays at 7:30 pm", now).unwrap();
//! assert_eq!(understood.schedule.to_string(), "Every weekday at 19:30");
//! ```

mod bounds;
mod clock;
mod counted;
mod days;
mod finish;
mod hours;
mod moments;
mod named;
mod parts;
mod reader;
mod say;
#[cfg(test)]
mod tests;
mod vocabulary;
mod wish;
mod words;

pub use named::{Named, read_named};
pub use wish::{Wish, take_out};

use jiff::civil::{Date, DateTime, Time};

pub use moments::Moments;
pub use parts::{MonthDay, Months, Nth, Weekdays, What};

/// The longest text that is looked at. A sentence about a time is shorter.
const LONGEST: usize = 400;

/// When something is due: whenever one of its rules says so.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Schedule {
    /// At least one, no two with the same days.
    rules: Vec<Rule>,
}

/// Days, times on these days, and from when until when.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Rule {
    /// Which days.
    pub days: Days,
    /// Only in these months.
    pub months: Months,
    /// When on each of these days.
    pub times: Times,
    /// Not before this day. Rhythms such as "every other week" are counted from here.
    pub from: Option<Date>,
    /// Not after this day.
    pub until: Option<Date>,
}

/// Which days.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Days {
    /// Every so many days, counted from [`Rule::from`].
    Every(u16),
    /// Days of the week, every so many weeks, counted from the week of [`Rule::from`].
    Weekly {
        /// Which.
        on: Weekdays,
        /// Every so many weeks.
        every: u16,
    },
    /// Days of the month, in order. In months that do not have one, nothing happens.
    Monthly(Vec<MonthDay>),
    /// Just these, in order.
    Dates(Vec<Date>),
}

/// When on a day, to the minute.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Times {
    /// At these times, in order.
    At(Vec<Time>),
    /// Again and again.
    Every {
        /// Every so many minutes, at most a day.
        minutes: u16,
        /// From when until when, both included. If the end is earlier than the beginning, it is on the next day.
        /// `None`: all day, beginning at midnight.
        window: Option<(Time, Time)>,
    },
}

/// A schedule and what was assumed to arrive at it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Understood {
    /// What it means.
    pub schedule: Schedule,
    /// What was not said, or could mean something else, in words for people.
    pub notes: Vec<String>,
}

/// Why a text is not a schedule.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{what}")]
pub struct Misunderstood {
    /// What is wrong, in words for people.
    pub what: String,
    /// What to write instead.
    pub hint: String,
    /// It was understood, but it is nothing that a clock can tell, such as "when it rains". Asking a model what
    /// is meant would not help.
    pub hopeless: bool,
}

impl Misunderstood {
    fn new(what: impl Into<String>, hint: impl Into<String>) -> Self {
        Self { what: what.into(), hint: hint.into(), hopeless: false }
    }

    fn hopeless(what: impl Into<String>, hint: impl Into<String>) -> Self {
        Self { hopeless: true, ..Self::new(what, hint) }
    }
}

/// Reads what somebody has written. `now` is what the clock on the wall says; "tomorrow" is the day after it.
pub fn read(text: &str, now: DateTime) -> Result<Understood, Misunderstood> {
    if text.chars().count() > LONGEST {
        return Err(Misunderstood::new(
            "This is too long for a schedule.",
            "Say only when, such as “weekdays at 8”.",
        ));
    }
    reader::read(&words::tokens(text)?, now)
}

/// How a model has to answer when it is asked what somebody meant. Part of its instructions.
pub const SENTENCES: &str = "\
Answer with one sentence in exactly one of these forms. Times are in 24 hours, dates are written out in full.
Every day at 07:30
Every weekday at 07:30 and 18:00
Every Monday, Wednesday and Friday at 06:15
Every other Tuesday at 12:00, from 5 January 2027
Every 3 days at 09:00, from 5 January 2027 until 1 April 2027
On the 1st and 15th of every month at 09:00
On the last Friday of every month at 17:00
On the first Monday of January, April, July and October at 09:00
Every year on the 25th of December at 08:00
On 3 March 2027 at 10:00
Every 45 minutes from 08:00 to 22:00 on Saturdays and Sundays
Several of them are joined with a semicolon: Every weekday at 07:30; every Saturday and Sunday at 09:00";

/// Takes the answer of a model that was told [`SENTENCES`].
///
/// Only a sentence that is exactly one of ours is accepted. Whatever else a model says, however sensible it may
/// sound, is refused, so that nothing is assumed twice.
pub fn from_model(answer: &str, now: DateTime) -> Result<Schedule, Misunderstood> {
    let answer = answer.trim().trim_end_matches('.');
    let schedule = read(answer, now)?.schedule;
    if schedule.to_string().eq_ignore_ascii_case(answer) {
        return Ok(schedule);
    }
    Err(Misunderstood::new(
        format!("The model has answered “{}”, which leaves something open.", crate::text::plain(answer, 80)),
        "Say it in other words, such as “weekdays at 8”.",
    ))
}

impl Schedule {
    /// Puts rules together: those for the same days become one.
    fn new(rules: Vec<Rule>) -> Self {
        let mut merged: Vec<Rule> = Vec::new();
        for rule in rules {
            let same = merged.iter_mut().find(|other| {
                other.days == rule.days
                    && other.months == rule.months
                    && other.from == rule.from
                    && other.until == rule.until
            });
            match (same, rule) {
                (Some(Rule { times: Times::At(times), .. }), Rule { times: Times::At(more), .. }) => {
                    times.extend(more);
                    times.sort_unstable();
                    times.dedup();
                }
                (Some(same), rule) if same.times == rule.times => {}
                (_, rule) => merged.push(rule),
            }
        }
        Self { rules: merged }
    }

    /// Its rules.
    pub fn rules(&self) -> &[Rule] {
        &self.rules
    }
}
