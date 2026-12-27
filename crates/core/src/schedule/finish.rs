//! Makes rules of what was said, and says what was assumed.

use std::collections::BTreeMap;

use jiff::ToSpan as _;
use jiff::civil::{Date, DateTime, Time};

use super::days::next_time;
use super::parts::{MonthDay, Months, Weekdays};
use super::reader::{Draft, Said};
use super::words::Unit;
use super::{Days, Misunderstood, Rule, Times, say};

/// What stands behind "every so many days" may not be more than this.
const LONGEST_RHYTHM: u32 = 366;

type Result<T> = std::result::Result<T, Misunderstood>;

impl Draft {
    /// Settles what was left open.
    pub(super) fn finish(&mut self, now: DateTime) -> Result<Vec<Rule>> {
        if let Some(moment) = self.moment {
            // To the full minute after it: "in 1 minute" is not at once.
            let minute = Time::constant(moment.hour(), moment.minute(), 0, 0);
            let later = i64::from(moment.second() > 0 || moment.subsec_nanosecond() > 0);
            let moment = moment.date().to_datetime(minute).saturating_add(later.minutes());
            return Ok(vec![rule(Days::Dates(vec![moment.date()]), Times::At(vec![moment.time()]))]);
        }
        self.settle_today(now);
        let (times, next_day) = self.settle_times()?;
        let mut rules = self.settle_days(now, &times)?;
        for rule in &mut rules {
            rule.times = times.clone();
            if next_day {
                self.move_to_next_day(&mut rule.days)?;
            }
            self.settle_bounds(rule, now)?;
        }
        Ok(rules)
    }

    fn settle_days(&mut self, now: DateTime, times: &Times) -> Result<Vec<Rule>> {
        let kinds = [!self.weekdays.is_empty(), !self.month_days.is_empty(), !self.dates.is_empty()];
        if kinds.iter().filter(|&&said| said).count() > 1 {
            return Err(Misunderstood::new(
                "A day of the week and a date cannot both be asked for.",
                "Give one of them, such as “every Friday” or “on the 13th”.",
            ));
        }
        self.say_that_it_repeats();
        let mut rules = if !self.dates.is_empty() {
            self.dated(now)?
        } else if !self.month_days.is_empty() {
            vec![self.monthly(now, times)?]
        } else if !self.weekdays.is_empty() || !self.except.is_empty() {
            vec![self.weekly()?]
        } else {
            vec![self.rhythmic(now, times)?]
        };
        let Some(months) = self.months else { return Ok(rules) };
        for rule in rules.iter_mut().filter(|rule| !matches!(rule.days, Days::Dates(_))) {
            rule.months = rule.months.both(months);
            if rule.months.is_empty() {
                return Err(Misunderstood::new(
                    "These months have nothing in common.",
                    "Name the months, such as “on the 1st of January and July at 9”.",
                ));
            }
        }
        Ok(rules)
    }

    /// "Friday at 9" may be meant once.
    fn say_that_it_repeats(&mut self) {
        if self.rhythm.is_some() || self.repeats || !self.month_days.is_empty() || !self.dates.is_empty() {
            return;
        }
        let mut days = self.weekdays.iter();
        if let (Some(day), None) = (days.next(), days.next()) {
            let day = say::weekday(day);
            self.notes.push(format!("Read as every {day}. For just one time, say “this {day}”."));
        } else if self.is_daily() && self.interval.is_none() && self.length.is_none() && self.from.is_none() {
            self.notes.push("No day was given, so it is every day.".to_owned());
        }
    }

    fn dated(&mut self, now: DateTime) -> Result<Vec<Rule>> {
        let mut yearly: BTreeMap<i8, Vec<MonthDay>> = BTreeMap::new();
        let mut dates = Vec::new();
        for said in std::mem::take(&mut self.dates) {
            match said {
                Said::Exact(date) => dates.push(date),
                Said::Yearless(month, day) if self.repeats => {
                    yearly.entry(month).or_default().push(MonthDay::Day(day));
                }
                Said::Yearless(month, day) => {
                    let Some(date) = next_time(month, day, now.date()) else { continue };
                    let name = say::month(month).unwrap_or("that month");
                    self.notes.push(format!(
                        "Read as once, on {}. For each year, say “every year on {day} {name}”.",
                        say::date(date)
                    ));
                    dates.push(date);
                }
            }
        }
        let fits = if dates.is_empty() { Some((1, Unit::Year)) } else { None };
        if self.rhythm.is_some() && self.rhythm != fits {
            return Err(mixed_rhythm());
        }
        let nothing = || Times::At(Vec::new());
        let mut rules: Vec<Rule> = yearly
            .into_iter()
            .map(|(month, mut days)| {
                days.sort_by_key(|day| day.order());
                days.dedup();
                Rule { months: Months::one(month), ..rule(Days::Monthly(days), nothing()) }
            })
            .collect();
        dates.sort_unstable();
        dates.dedup();
        if !dates.is_empty() {
            rules.push(rule(Days::Dates(dates), nothing()));
        }
        Ok(rules)
    }

    fn monthly(&mut self, now: DateTime, times: &Times) -> Result<Rule> {
        let mut days = self.month_days.clone();
        days.sort_by_key(|day| day.order());
        days.dedup();
        if let Some((count, Unit::Month)) = self.count {
            count_fits(count, days.len(), "month")?;
        }
        let months = match self.rhythm {
            None | Some((1, Unit::Month | Unit::Day | Unit::Year)) => Months::ALL,
            Some((1, Unit::Quarter)) => Months::every(3, 1),
            Some((step, Unit::Month)) => self.months_in_steps(step, &days, now, times)?,
            Some((step, Unit::Quarter)) => self.months_in_steps(step.saturating_mul(3), &days, now, times)?,
            Some(_) => return Err(mixed_rhythm()),
        };
        let named = self.months.map_or(months, |named| named.both(months));
        // 2028 is a leap year.
        let there = |day: i8| named.iter().any(|month| Date::new(2028, month, day).is_ok());
        if let Some(day) = days.iter().find_map(|day| {
            if let MonthDay::Day(day) = day { Some(*day) } else { None }.filter(|&day| !there(day))
        }) {
            return Err(Misunderstood::new(
                format!("None of these months has a {}.", say::ordinal(u32::from(day.unsigned_abs()))),
                "Say “on the last day of June and September at 9” if you mean the end.",
            ));
        }
        let too_short = days.iter().any(|day| matches!(day, MonthDay::Day(29..=31)));
        if too_short && months == Months::ALL && self.months.is_none() {
            self.notes.push(
                "Months that are too short for this are left out. For the end of each month, say “the last day”."
                    .to_owned(),
            );
        }
        Ok(Rule { months, ..rule(Days::Monthly(days), Times::At(Vec::new())) })
    }

    /// Which months "every 3 months" are, counted from the next time that one of the days comes.
    fn months_in_steps(&self, step: u32, days: &[MonthDay], now: DateTime, times: &Times) -> Result<Months> {
        if step == 0 || 12 % step != 0 {
            return Err(Misunderstood::new(
                format!("Every {step} months does not come out even in a year."),
                "Name the months, such as “on the 1st of January, June and November”.",
            ));
        }
        let start = self.from.unwrap_or_else(|| first_day(now, times));
        let first = (0..62)
            .filter_map(|ahead: i64| start.checked_add(ahead.days()).ok())
            .find(|&date| days.iter().any(|day| day.is(date)))
            .unwrap_or(start);
        Ok(Months::every(step, first.month()))
    }

    fn weekly(&self) -> Result<Rule> {
        let days = if self.weekdays.is_empty() { Weekdays::ALL } else { self.weekdays };
        let days = days.without(self.except);
        if days.is_empty() {
            return Err(Misunderstood::new("This leaves no day.", "Say it like “every day except Sunday”."));
        }
        if let Some((count, Unit::Week)) = self.count {
            count_fits(count, days.count() as usize, "week")?;
        }
        let every = match self.rhythm {
            None | Some((1, Unit::Day | Unit::Week)) => 1,
            Some((weeks @ 1..=52, Unit::Week)) => weeks as u16,
            Some(_) => return Err(mixed_rhythm()),
        };
        Ok(rule(Days::Weekly { on: days, every }, Times::At(Vec::new())))
    }

    /// Nothing but "every so many units" was said, or nothing at all.
    fn rhythmic(&mut self, now: DateTime, times: &Times) -> Result<Rule> {
        if let Some((_, unit @ (Unit::Week | Unit::Month))) = self.count {
            let example = if unit == Unit::Week { "on Monday and Thursday" } else { "on the 1st and 15th" };
            return Err(Misunderstood::new(
                "It is not said on which days.",
                format!("Add them, such as “{example}”."),
            ));
        }
        let first = self.from.unwrap_or_else(|| first_day(now, times));
        let days = match self.rhythm.unwrap_or((1, Unit::Day)) {
            (count @ 1..=LONGEST_RHYTHM, Unit::Day) => Days::Every(count as u16),
            (weeks @ 1..=52, Unit::Week) => {
                let day = first.weekday();
                self.notes.push(format!("No day was given, so it is {}.", say::weekday(day)));
                Days::Weekly { on: Weekdays::one(day), every: weeks as u16 }
            }
            (_, unit @ (Unit::Month | Unit::Quarter)) | (1, unit @ Unit::Year) => {
                self.notes.push("No day was given, so it is the first of the month.".to_owned());
                self.month_days = vec![MonthDay::Day(1)];
                if unit == Unit::Year && self.months.is_none() {
                    self.months = Some(Months::one(1));
                }
                return self.monthly(now, times);
            }
            _ => return Err(mixed_rhythm()),
        };
        Ok(rule(days, Times::At(Vec::new())))
    }

    /// "Friday night at 1" is on Saturday.
    fn move_to_next_day(&mut self, days: &mut Days) -> Result<()> {
        match days {
            Days::Weekly { on, .. } => *on = on.day_after(),
            Days::Dates(dates) => dates.iter_mut().for_each(|date| *date = date.saturating_add(1.day())),
            Days::Every(_) => return Ok(()),
            Days::Monthly(_) => {
                return Err(Misunderstood::new(
                    "It is not clear which day this night belongs to.",
                    "Name the day on which it is after midnight, such as “on the 2nd at 1:00”.",
                ));
            }
        }
        self.notes.push("This is after midnight, so it is on the day after.".to_owned());
        Ok(())
    }

    fn settle_bounds(&mut self, rule: &mut Rule, now: DateTime) -> Result<()> {
        if let Days::Dates(dates) = &rule.days {
            if self.from.is_some() || self.until.is_some() || self.length.is_some() {
                return Err(Misunderstood::new(
                    "A single date has no beginning and no end.",
                    "Leave one of them out, such as “every day at 9 until 1 April”.",
                ));
            }
            if dates.last().is_some_and(|&last| last < first_day(now, &rule.times)) {
                self.notes.push("This is over already.".to_owned());
            }
            return Ok(());
        }
        (rule.from, rule.until) = (self.from, self.until);
        let start = rule.from.unwrap_or_else(|| first_day(now, &rule.times));
        if let Some((count, unit)) = self.length {
            let count = i64::from(count);
            let span = match unit {
                Unit::Day => count.days(),
                Unit::Week => count.weeks(),
                Unit::Month => count.months(),
                _ => count.years(),
            };
            rule.from = Some(start);
            rule.until = start.checked_add(span).ok().and_then(|end| end.yesterday().ok());
        }
        // Rhythms need a day to be counted from.
        match rule.days {
            Days::Every(2..) => rule.from = Some(start),
            Days::Weekly { on, every: 2.. } => {
                rule.from = (0..7)
                    .filter_map(|ahead: i64| start.checked_add(ahead.days()).ok())
                    .find(|date| on.contains(date.weekday()));
            }
            _ => {}
        }
        if let (Some(from), Some(until)) = (rule.from, rule.until)
            && until < from
        {
            return Err(Misunderstood::new(
                format!("It would end on {}, before it begins.", say::date(until)),
                "Look at the dates again.",
            ));
        }
        if rule.until.is_some_and(|until| until < first_day(now, &rule.times)) {
            self.notes.push("This is over already.".to_owned());
        }
        Ok(())
    }
}

fn rule(days: Days, times: Times) -> Rule {
    // All seven days are every day.
    let whole_week = days == Days::Weekly { on: Weekdays::ALL, every: 1 };
    let days = if whole_week { Days::Every(1) } else { days };
    Rule { days, months: Months::ALL, times, from: None, until: None }
}

/// Today, unless all times of today have passed.
fn first_day(now: DateTime, times: &Times) -> Date {
    let last = match times {
        Times::At(times) => times.last().copied().unwrap_or(Time::MAX),
        Times::Every { window: Some((first, last)), .. } if first <= last => *last,
        Times::Every { .. } => Time::MAX,
    };
    if last > now.time() { now.date() } else { now.date().saturating_add(1.day()) }
}

fn count_fits(count: u32, days: usize, unit: &str) -> Result<()> {
    if count as usize == days {
        return Ok(());
    }
    Err(Misunderstood::new(
        format!("It says {count} times a {unit}, and then names {days}."),
        "Leave one of them out, such as “on Monday and Thursday at 9”.",
    ))
}

fn mixed_rhythm() -> Misunderstood {
    Misunderstood::new(
        "This rhythm is more than a schedule can hold.",
        "Say it like “every 3 days”, “every other Friday” or “on the 1st of January and July”.",
    )
}
