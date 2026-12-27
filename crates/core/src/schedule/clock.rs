//! Times of the day: `7:30 pm`, `half past seven`, `noon`, `every 20 minutes`, `from 9 to 17`.

use jiff::{ToSpan as _, civil::Time};

use super::Misunderstood;
use super::reader::{Reader, Said, Step, Stop};
use super::words::{Part, Unit, Word};

/// A time of the day as it was said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Clock {
    /// Since midnight, at most a whole day.
    pub minutes: u32,
    /// It is certain which half of the day is meant.
    pub sure: bool,
    /// The full hour was said and nothing else, as in "at 8".
    pub bare: bool,
    /// It was said that it is in the later half, as in "8 pm", or in the earlier one.
    pub later_half: Option<bool>,
}

impl Clock {
    pub const fn sure(minutes: u32) -> Self {
        Self { minutes, sure: true, bare: false, later_half: None }
    }

    /// Before noon, or after it, as was said.
    const fn said(self, later: bool) -> Self {
        let minutes = if later { self.in_the_afternoon().minutes } else { self.minutes % (12 * 60) };
        Self { minutes, sure: true, bare: false, later_half: Some(later) }
    }

    /// The same twelve hours later, unless it is in the afternoon already.
    pub const fn in_the_afternoon(self) -> Self {
        let minutes = if self.minutes < 12 * 60 { self.minutes + 12 * 60 } else { self.minutes };
        Self::sure(minutes)
    }

    /// What is meant in this part of the day, and whether that is after midnight and so on the next day.
    pub const fn in_part(self, part: Part) -> (Self, bool) {
        let hour = self.minutes / 60;
        if self.sure {
            return (self, false);
        }
        match part {
            Part::Morning => (Self::sure(self.minutes), false),
            Part::Evening | Part::Night if hour == 12 => (Self::sure(self.minutes - 12 * 60), true),
            Part::Night if hour < 6 => (Self::sure(self.minutes), true),
            Part::Afternoon | Part::Evening | Part::Night => (self.in_the_afternoon(), false),
        }
    }

    pub fn time(self) -> Time {
        let minutes = self.minutes % (24 * 60);
        Time::midnight().saturating_add(i64::from(minutes).minutes())
    }
}

impl Reader<'_> {
    /// `in 20 minutes`, `in half an hour`, `in 3 days`, `two hours from now`.
    pub fn relative(&mut self) -> Step {
        let found = self.attempt(|reader| {
            let before = reader.eat(Word::In);
            let half = reader.eat(Word::Half);
            let count = reader.count_of_units(half)?;
            let unit = reader.take(|word| if let Word::Unit(unit, _) = word { Some(unit) } else { None })?;
            let after = reader.eat(Word::From) && reader.eat(Word::Now);
            (before || after).then_some((half, count, unit))
        });
        let Some((half, count, unit)) = found else { return Ok(false) };
        if self.draft.has_days() || self.draft.has_times() {
            return Err(Stop::Mixed);
        }
        let count = i64::from(count);
        let span = match unit {
            Unit::Minute => count.minutes(),
            Unit::Hour if half => 30.minutes(),
            Unit::Hour => count.hours(),
            Unit::Day => count.days(),
            Unit::Week => count.weeks(),
            Unit::Month => count.months(),
            Unit::Second | Unit::Quarter | Unit::Year => return Err(self.unclear().into()),
        };
        let then = self.now.checked_add(span).map_err(|_| self.unclear())?;
        if matches!(unit, Unit::Minute | Unit::Hour) {
            self.draft.moment = Some(then);
        } else {
            self.draft.dates.push(Said::Exact(then.date()));
        }
        Ok(true)
    }

    fn count_of_units(&mut self, half: bool) -> Option<u32> {
        self.take(|word| match word {
            Word::Number(count, _) if !half => Some(count),
            Word::A => Some(1),
            _ => None,
        })
    }

    /// `every 45 minutes`, `every other hour`, `hourly`.
    pub fn interval(&mut self) -> Step {
        let Some(minutes) = self.attempt(Self::interval_minutes) else { return Ok(false) };
        if minutes == 0 {
            return Err(Misunderstood::hopeless(
                "Nothing can be done more often than once a minute.",
                "Say it like “every 5 minutes from 8 to 9”.",
            )
            .into());
        }
        if self.draft.interval.replace(minutes).is_some() || !self.draft.times.is_empty() {
            return Err(Stop::Mixed);
        }
        // "Every hour on the hour" says it twice.
        self.attempt(|reader| {
            reader.skip(&[Word::On, Word::The]);
            (reader.peek(0) == Some(Word::Unit(Unit::Hour, false))).then(|| reader.at += 1)
        });
        Ok(true)
    }

    /// Zero if it was seconds.
    fn interval_minutes(&mut self) -> Option<u32> {
        if self.eat(Word::Rhythm(1, Unit::Hour)) {
            return Some(60);
        }
        if self.eat(Word::Rhythm(1, Unit::Minute)) {
            return Some(1);
        }
        if self.eat(Word::Half) && self.eat(Word::Rhythm(1, Unit::Hour)) {
            return Some(30);
        }
        if !self.eat(Word::Every) {
            return None;
        }
        if self.eat(Word::Half) {
            self.eat(Word::A);
            return self.eat(Word::Unit(Unit::Hour, false)).then_some(30);
        }
        if self.eat(Word::Unit(Unit::Quarter, false)) {
            self.skip(&[Word::Of, Word::A]);
            return self.eat(Word::Unit(Unit::Hour, false)).then_some(15);
        }
        let count = self
            .take(|word| match word {
                Word::Number(count, _) | Word::Ordinal(count) => Some(count),
                Word::Other => Some(2),
                _ => None,
            })
            .unwrap_or(1);
        let unit = self.take(|word| match word {
            Word::Unit(unit @ (Unit::Second | Unit::Minute | Unit::Hour), _) => Some(unit),
            _ => None,
        })?;
        match unit {
            Unit::Hour => {
                let more = self.attempt(|reader| {
                    if !reader.eat(Word::And) {
                        return None;
                    }
                    if reader.eat(Word::A) {
                        return reader.eat(Word::Half).then_some(30);
                    }
                    let minutes = reader.take(|word| match word {
                        Word::Number(count @ 1..60, _) => Some(count),
                        _ => None,
                    })?;
                    reader.eat(Word::Unit(Unit::Minute, true)).then_some(minutes)
                });
                Some(count.saturating_mul(60).saturating_add(more.unwrap_or(0)))
            }
            Unit::Minute => Some(count),
            _ => Some(0),
        }
    }

    /// `from 9 to 17`, `between 8 am and 10 pm`, `9-17`, `starting at 9`.
    pub fn window(&mut self) -> Step {
        let found = self.attempt(|reader| {
            let opened = reader.eat(Word::From) || reader.eat(Word::Between);
            let begins = !opened && reader.eat(Word::Starting);
            let ends = !opened && !begins && reader.eat(Word::Until);
            reader.skip(&[Word::At, Word::The]);
            let first = reader.clock()?;
            if ends {
                return Some((None, Some(first)));
            }
            let second = reader.attempt(|reader| {
                let joins = [Word::To, Word::Until, Word::Dash, Word::And];
                let join = reader.take(|word| joins.contains(&word).then_some(word))?;
                // "At 9 and 17" are two times; only "between" makes a stretch of them.
                (join != Word::And || opened).then_some(())?;
                reader.skip(&[Word::At, Word::The]);
                reader.clock()
            });
            (opened || begins || second.is_some()).then_some((Some(first), second))
        });
        let Some((first, second)) = found else { return Ok(false) };
        if self.draft.window.is_some() || !self.draft.times.is_empty() {
            return Err(Stop::Mixed);
        }
        self.draft.window = Some((first, second));
        Ok(true)
    }

    /// `at 7:30 and 19:00`, `at night`.
    pub fn time(&mut self) -> Step {
        let at = self.eat(Word::At);
        self.skip(&[Word::The]);
        if let Some(part) = self.take(|word| if let Word::Part(part) = word { Some(part) } else { None }) {
            self.draft.part = Some(part);
            return Ok(true);
        }
        let Some(first) = self.clock() else {
            return if at { Err(self.unclear().into()) } else { Ok(false) };
        };
        if self.draft.has_times() {
            return Err(Stop::Mixed);
        }
        let mut times = vec![first];
        while let Some(next) = self.attempt(|reader| {
            if !reader.joined() {
                return None;
            }
            reader.eat(Word::At);
            reader.clock()
        }) {
            times.push(next);
        }
        if self.peek(0) == Some(Word::Or) {
            return Err(self.unclear().into());
        }
        self.settle_halves(&mut times);
        self.draft.times = times;
        Ok(true)
    }

    /// In "7 and 9 pm" both are in the evening; in "9 and 5 pm" only the last one is.
    pub fn settle_halves(&mut self, times: &mut [Clock]) {
        for index in (1..times.len()).rev() {
            let (earlier, later) = (times[index - 1], times[index]);
            let Some(half) = later.later_half.filter(|_| !earlier.sure) else { continue };
            let same = earlier.said(half);
            if same.minutes < later.minutes {
                times[index - 1] = same;
            } else if half {
                times[index - 1] = earlier.said(false);
            } else {
                continue;
            }
            if half {
                let (first, second) = (times[index - 1], times[index]);
                self.note(format!(
                    "The earlier time was read as {}, the later one as {}.",
                    shown(first),
                    shown(second)
                ));
            }
        }
    }

    /// One time of the day. Words that say in which half of the day it is belong to it.
    pub fn clock(&mut self) -> Option<Clock> {
        let clock = self.attempt(Self::clock_face)?;
        self.eat(Word::Oclock);
        if clock.sure {
            // 19:00 in the evening.
            self.attempt(|reader| reader.eat(Word::Pm).then_some(()));
            return Some(clock);
        }
        if self.eat(Word::Am) {
            return Some(clock.said(false));
        }
        if self.eat(Word::Pm) {
            return Some(clock.said(true));
        }
        let part = self.attempt(|reader| {
            if reader.eat(Word::In) {
                reader.skip(&[Word::The]);
            } else if !reader.eat(Word::At) {
                return None;
            }
            reader.take(|word| if let Word::Part(part) = word { Some(part) } else { None })
        });
        Some(part.map_or(clock, |part| {
            let clock = clock.in_part(part).0;
            Clock { later_half: Some(clock.minutes >= 12 * 60), ..clock }
        }))
    }

    /// What the hands show.
    fn clock_face(&mut self) -> Option<Clock> {
        if self.eat(Word::Noon) {
            return Some(Clock::sure(12 * 60));
        }
        if self.eat(Word::Midnight) {
            return Some(Clock::sure(0));
        }
        if let Some(clock) = self.attempt(Self::past_or_to) {
            return Some(clock);
        }
        if self.eat(Word::Half) {
            // The British "half seven".
            let hour = self.hour()?;
            self.note(format!("“Half {hour}” was read as {hour}:30."));
            return Some(face(hour, 30));
        }
        if let Some((hour, minute, sure)) = self.take(|word| {
            if let Word::Clock(hour, minute, sure) = word { Some((hour, minute, sure)) } else { None }
        }) {
            let minutes = u32::from(hour.unsigned_abs()) * 60 + u32::from(minute.unsigned_abs());
            return Some(Clock { minutes: minutes % (24 * 60), sure, bare: false, later_half: None });
        }
        let after_at = self.at > 0 && self.tokens[self.at - 1].word == Word::At;
        let (value, worded) = self
            .take(|word| if let Word::Number(value, worded) = word { Some((value, worded)) } else { None })?;
        // 1930, but only where nothing but a time can stand.
        if after_at && !worded && (1000..2400).contains(&value) && value % 100 < 60 {
            return Some(Clock::sure(value / 100 * 60 + value % 100));
        }
        // "3 March", "3 times", "3 hours", "3 Fridays".
        let counts = matches!(
            self.peek(0),
            Some(
                Word::Month(_)
                    | Word::Unit(..)
                    | Word::Times
                    | Word::Weekday(..)
                    | Word::Of
                    | Word::Slashes(..)
            )
        );
        if value > 24 || counts {
            return None;
        }
        if worded && (1..=12).contains(&value) {
            // "Seven thirty".
            let minute = self.attempt(|reader| {
                let minute = reader.take(|word| match word {
                    Word::Number(minute @ 10..60, true) => Some(minute),
                    _ => None,
                })?;
                (!matches!(reader.peek(0), Some(Word::Unit(..) | Word::Month(_)))).then_some(minute)
            });
            if let Some(minute) = minute {
                return Some(Clock { bare: false, ..face(value, minute) });
            }
        }
        Some(face(value, 0))
    }

    /// `half past seven`, `quarter to eight`, `ten minutes past six`, `twenty to noon`.
    fn past_or_to(&mut self) -> Option<Clock> {
        let after_at = self.at > 0 && self.tokens[self.at - 1].word == Word::At;
        self.eat(Word::A);
        let (minutes, alone) = self.take(|word| match word {
            Word::Half => Some((30, false)),
            Word::Unit(Unit::Quarter, false) => Some((15, false)),
            Word::Number(minutes @ 1..60, _) => Some((minutes, true)),
            _ => None,
        })?;
        let minutes_said = self.take(|word| matches!(word, Word::Unit(Unit::Minute, _)).then_some(()));
        let past = self.eat(Word::Past);
        // "At 10 to 5" is a time, "every hour, 10 to 5" is a stretch.
        if !past && (alone && minutes_said.is_none() && !after_at || !self.eat(Word::To)) {
            return None;
        }
        let hour = if self.eat(Word::Noon) {
            Clock::sure(12 * 60)
        } else if self.eat(Word::Midnight) {
            Clock::sure(24 * 60)
        } else {
            let hour = self.hour()?;
            (hour <= 12).then_some(())?;
            face(hour, 0)
        };
        let time = if past { hour.minutes + minutes } else { hour.minutes.checked_sub(minutes)? };
        Some(Clock { minutes: time % (24 * 60), bare: false, ..hour })
    }

    fn hour(&mut self) -> Option<u32> {
        self.take(|word| match word {
            Word::Number(hour @ 0..=24, _) => Some(hour),
            _ => None,
        })
    }
}

/// An hour from 1 to 12 may be in either half of the day.
fn face(hour: u32, minute: u32) -> Clock {
    let minutes = (hour * 60 + minute) % (24 * 60);
    Clock { minutes, sure: !(1..=12).contains(&hour), bare: minute == 0, later_half: None }
}

/// `07:30`.
pub(super) fn shown(clock: Clock) -> String {
    super::say::time(clock.time())
}
