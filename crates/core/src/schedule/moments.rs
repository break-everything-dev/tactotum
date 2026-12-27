//! From a schedule to the moments at which it is due.

use jiff::civil::{Date, Time};
use jiff::tz::{AmbiguousOffset, TimeZone};
use jiff::{Timestamp, ToSpan as _};

use super::{Days, Rule, Schedule, Times};

/// So many years without anything due mean that nothing will come. The rarest day, a fifth Monday in February,
/// comes every 28 years, or after 40 if there is a year like 2100 in between.
const YEARS_AHEAD: i64 = 40;
/// When the clocks are set back, something that is done at least this often, in minutes, goes on during the hour
/// that comes twice.
const GOES_ON: u16 = 60;
/// Minutes.
const DAY: i64 = 24 * 60;

/// The moments at which a schedule is due, one after the other. See [`Schedule::after`].
#[derive(Debug, Clone)]
pub struct Moments<'a> {
    rules: Vec<OfRule<'a>>,
}

#[derive(Debug, Clone)]
struct OfRule<'a> {
    rule: &'a Rule,
    zone: TimeZone,
    after: Timestamp,
    /// The day to look at next, and the last one.
    day: Option<Date>,
    end: Date,
    /// What is left of the day looked at last, in reverse.
    ready: Vec<Timestamp>,
}

impl Schedule {
    /// The moments after `after`, in order, none twice, for a clock on a wall in this time zone.
    ///
    /// - A time that is skipped when the clocks go forward comes as much later as they were moved: 2:30 becomes 3:30.
    /// - A time that comes twice when they go back counts the first time only. Things that are done at least every
    ///   hour simply go on.
    pub fn after(&self, after: Timestamp, zone: &TimeZone) -> Moments<'_> {
        let today = zone.to_datetime(after).date();
        // What began yesterday evening may go on after midnight.
        let yesterday = today.saturating_sub(1.day());
        let rules = self.rules.iter().map(|rule| {
            let first = rule.from.map_or(yesterday, |from| from.max(yesterday));
            let far = first.saturating_add(YEARS_AHEAD.years());
            OfRule {
                rule,
                zone: zone.clone(),
                after,
                day: Some(first),
                end: rule.until.map_or(far, |until| until.min(far)),
                ready: Vec::new(),
            }
        });
        Moments { rules: rules.collect() }
    }
}

impl Iterator for Moments<'_> {
    type Item = Timestamp;

    fn next(&mut self) -> Option<Timestamp> {
        let next = self.rules.iter_mut().filter_map(OfRule::peek).min()?;
        for rule in &mut self.rules {
            if rule.peek() == Some(next) {
                rule.ready.pop();
            }
        }
        Some(next)
    }
}

impl OfRule<'_> {
    fn peek(&mut self) -> Option<Timestamp> {
        while self.ready.is_empty() {
            let day = self.next_day()?;
            let mut moments = self.on(day);
            moments.retain(|&moment| moment > self.after);
            moments.sort_unstable_by(|one, other| other.cmp(one));
            moments.dedup();
            // The night of one day must not repeat what belongs to the next.
            self.after = moments.first().copied().unwrap_or(self.after);
            self.ready = moments;
        }
        self.ready.last().copied()
    }

    /// The next day that the rule speaks of.
    fn next_day(&mut self) -> Option<Date> {
        while let Some(day) = self.day {
            let found = match &self.rule.days {
                Days::Dates(dates) => dates.iter().copied().find(|&date| date >= day),
                _ => (day <= self.end).then_some(day),
            }?;
            self.day = found.tomorrow().ok();
            if self.rule.is_on(found) {
                return Some(found);
            }
        }
        None
    }

    fn on(&self, day: Date) -> Vec<Timestamp> {
        match &self.rule.times {
            Times::At(times) => times
                .iter()
                .filter_map(|&time| self.zone.to_ambiguous_timestamp(day.to_datetime(time)).compatible().ok())
                .collect(),
            Times::Every { minutes, window } => {
                let minute = |time: Time| i64::from(time.hour()) * 60 + i64::from(time.minute());
                let (first, last) = window.map_or((0, DAY - 1), |(first, last)| {
                    let (first, last) = (minute(first), minute(last));
                    (first, if last < first { last + DAY } else { last })
                });
                let every = usize::from((*minutes).max(1));
                (first..=last).step_by(every).flat_map(|minute| self.steady(day, minute, *minutes)).collect()
            }
        }
    }

    /// The moments at which the clock on the wall shows a time that comes again and again: none if the clocks jump
    /// over it, and two if it comes twice and a pause of an hour would be noticed.
    fn steady(&self, day: Date, minute: i64, every: u16) -> Vec<Timestamp> {
        let date = day.saturating_add((minute / DAY).days());
        let moment = date.to_datetime(Time::midnight().saturating_add((minute % DAY).minutes()));
        let offsets = match self.zone.to_ambiguous_timestamp(moment).offset() {
            AmbiguousOffset::Unambiguous { offset } => vec![offset],
            AmbiguousOffset::Gap { .. } => Vec::new(),
            AmbiguousOffset::Fold { before, after } if every <= GOES_ON => vec![before, after],
            AmbiguousOffset::Fold { before, .. } => vec![before],
        };
        offsets.into_iter().filter_map(|offset| offset.to_timestamp(moment).ok()).collect()
    }
}

impl Rule {
    /// Whether something is due on this day, at whatever time.
    fn is_on(&self, day: Date) -> bool {
        if self.from.is_some_and(|from| day < from)
            || self.until.is_some_and(|until| day > until)
            || !self.months.contains(day.month())
        {
            return false;
        }
        let since = |start: Date| day.duration_since(start).as_hours() / 24;
        match &self.days {
            Days::Every(1) => true,
            Days::Every(days) => self.from.is_some_and(|from| since(from) % i64::from(*days) == 0),
            Days::Weekly { on, every } => {
                let in_rhythm = |from: Date| {
                    let monday =
                        from.saturating_sub(i64::from(from.weekday().to_monday_zero_offset()).days());
                    since(monday) / 7 % i64::from(*every) == 0
                };
                on.contains(day.weekday()) && (*every == 1 || self.from.is_some_and(in_rhythm))
            }
            Days::Monthly(days) => days.iter().any(|which| which.is(day)),
            Days::Dates(dates) => dates.contains(&day),
        }
    }
}
