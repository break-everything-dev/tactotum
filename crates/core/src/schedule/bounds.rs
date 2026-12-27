//! From when until when, and how often: `until 1 April`, `for the next 5 days`, `next week`, `twice a day`.

use jiff::ToSpan as _;
use jiff::civil::{Date, Weekday};

use super::Misunderstood;
use super::days::{next_time, no_such_day};
use super::reader::{Reader, Said, Step, Stop};
use super::words::{Unit, Word};

impl Reader<'_> {
    /// `twice a day`, `3 times a week`, `once a month`, `once`.
    pub fn count(&mut self) -> Step {
        let found = self.attempt(|reader| {
            let (count, number) = reader.take(|word| match word {
                Word::Once => Some((1, false)),
                Word::Twice => Some((2, false)),
                Word::Number(count, _) => Some((count, true)),
                _ => None,
            })?;
            if number && !reader.eat(Word::Times) {
                return None;
            }
            if let Some(unit) =
                reader.take(|word| if let Word::Rhythm(1, unit) = word { Some(unit) } else { None })
            {
                return Some((count, Some(unit)));
            }
            let unit = reader.attempt(|reader| {
                (reader.eat(Word::A) || reader.eat(Word::Every)).then_some(())?;
                reader.take(|word| if let Word::Unit(unit, false) = word { Some(unit) } else { None })
            });
            Some((count, unit))
        });
        let Some((count, unit)) = found else { return Ok(false) };
        match (count, unit) {
            // "Once every 3 days", "once on Friday".
            (1, None) => {}
            (_, None) => {
                return Err(Misunderstood::new(
                    "A schedule cannot count how often it was followed.",
                    "Say until when, such as “every day at 9 until 1 April” or “for the next 5 days at 9”.",
                )
                .into());
            }
            (count @ 1..=60, Some(Unit::Hour)) if 60 % count == 0 => {
                if self.draft.interval.replace(60 / count).is_some() {
                    return Err(Stop::Mixed);
                }
            }
            (1, Some(unit @ (Unit::Day | Unit::Week | Unit::Month | Unit::Quarter | Unit::Year))) => {
                if unit == Unit::Day {
                    self.more_days()?;
                }
                self.draft.rhythm = Some((1, unit));
                self.draft.repeats = true;
            }
            (2..=48, Some(unit @ (Unit::Day | Unit::Week | Unit::Month))) => {
                self.draft.count = Some((count, unit));
                self.draft.repeats = true;
                if unit == Unit::Day && !self.draft.has_days() {
                    self.draft.rhythm = Some((1, Unit::Day));
                }
            }
            _ => return Err(self.unclear().into()),
        }
        Ok(true)
    }

    /// `until 1 April`, `from 3 to 9 May`, `starting tomorrow`, `for two weeks`.
    pub fn bound(&mut self) -> Step {
        let before = self.at;
        let found = if self.eat(Word::For) {
            self.length()
        } else if self.eat(Word::Until) {
            self.until()?
        } else if self.eat(Word::Starting) || self.eat(Word::From) {
            self.from()?
        } else {
            self.days_of_one_month()?
        };
        if !found {
            self.at = before;
        }
        Ok(found)
    }

    /// `the next 5 days`, `2 weeks`, `a month`.
    fn length(&mut self) -> bool {
        self.skip(&[Word::The]);
        self.eat(Word::Next);
        self.count_of_long_units()
    }

    fn count_of_long_units(&mut self) -> bool {
        let found = self.attempt(|reader| {
            let count = reader.take(|word| match word {
                Word::Number(count @ 1..=1000, _) => Some(count),
                Word::A => Some(1),
                _ => None,
            })?;
            reader.take(|word| match word {
                Word::Unit(unit @ (Unit::Day | Unit::Week | Unit::Month | Unit::Year), _) => {
                    Some((count, unit))
                }
                Word::Rhythm(weeks, Unit::Week) => Some((weeks, Unit::Week)),
                _ => None,
            })
        });
        if found.is_some() {
            self.draft.length = found;
        }
        found.is_some()
    }

    fn until(&mut self) -> Result<bool, Stop> {
        self.skip(&[Word::On, Word::The]);
        if let Some(end) = self.end_of()? {
            self.draft.until = Some(end);
            return Ok(true);
        }
        if let Some(date) = self.day_said()? {
            self.draft.until = Some(date);
            return Ok(true);
        }
        let Some(month) = self.month() else { return Ok(false) };
        // Until April, not including it.
        let first = match self.year() {
            Some(year) => Date::new(year, month, 1).ok(),
            None => next_time(month, 1, self.now.date()),
        };
        let last = first.and_then(|first| first.yesterday().ok()).ok_or_else(|| self.unclear())?;
        let name = super::say::month(month).unwrap_or("that month");
        let day = super::say::date(last);
        self.note(format!("The last day is {day}. To go on through {name}, say “until the end of {name}”."));
        self.draft.until = Some(last);
        Ok(true)
    }

    /// `the end of March`, `the end of the week`.
    fn end_of(&mut self) -> Result<Option<Date>, Stop> {
        if !self.eat(Word::End) {
            return Ok(None);
        }
        self.eat(Word::Of);
        self.skip(&[Word::The]);
        let next = self.eat(Word::Next);
        self.eat(Word::This);
        let today = self.now.date();
        let end = if let Some(month) = self.month() {
            match self.year() {
                Some(year) => Date::new(year, month, 1).ok().map(Date::last_of_month),
                None => (0..=1)
                    .filter_map(|years| Date::new(today.year() + years, month, 1).ok())
                    .map(Date::last_of_month)
                    .find(|&end| end >= today),
            }
        } else {
            self.take(|word| if let Word::Unit(unit, false) = word { Some(unit) } else { None })
                .and_then(|unit| this_or_next(today, unit, next))
                .map(|(_, end)| end)
        };
        end.map(Some).ok_or_else(|| self.unclear().into())
    }

    fn from(&mut self) -> Result<bool, Stop> {
        self.skip(&[Word::On, Word::From, Word::The]);
        if self.eat(Word::Now) {
            self.eat(Word::On);
            return Ok(true);
        }
        let joins = |word| matches!(word, Word::To | Word::Until | Word::Dash).then_some(());
        // From Monday to Friday
        let several =
            matches!(self.peek(0), Some(Word::Weekday(..))) && self.peek(1).and_then(joins).is_some();
        if let Some((days, _)) = several.then(|| self.weekday_list()).flatten() {
            self.add_weekdays(days)?;
            return Ok(true);
        }
        if self.days_of_one_month()? {
            return Ok(true);
        }
        // From June to August
        if let Some(months) = self.attempt(|reader| reader.month_list().filter(|months| months.count() > 1)) {
            self.draft.months = Some(months);
            return Ok(true);
        }
        let start = if let Some(date) = self.day_said()? {
            date
        } else {
            let Some(month) = self.month() else { return Ok(false) };
            let first = match self.year() {
                Some(year) => Date::new(year, month, 1).ok(),
                None => next_time(month, 1, self.now.date()),
            };
            first.ok_or_else(|| self.unclear())?
        };
        self.draft.from = Some(start);
        self.eat(Word::On);
        let before = self.at;
        if self.take(joins).is_some() {
            if !self.until()? {
                self.at = before;
            } else if let Some(until) = self.draft.until.filter(|&until| until < start) {
                let has_year = self.tokens[before..self.at].iter().any(|token| {
                    matches!(
                        token.word,
                        Word::Number(2000.., _) | Word::Date(_) | Word::Slashes(_, _, Some(_))
                    )
                });
                if !has_year {
                    // From 20 December until 5 January: the end is in the year after the beginning.
                    self.draft.until = next_time(until.month(), until.day(), start);
                }
            }
        }
        Ok(true)
    }

    /// `1 to 5 March`: only the end has a month.
    fn days_of_one_month(&mut self) -> Result<bool, Stop> {
        let found = self.attempt(|reader| {
            let day = |reader: &mut Self| {
                reader.skip(&[Word::The]);
                reader.take(|word| match word {
                    Word::Number(day @ 1..=31, _) | Word::Ordinal(day @ 1..=31) => Some(day as i8),
                    _ => None,
                })
            };
            let first = day(reader)?;
            reader.take(|word| matches!(word, Word::To | Word::Until | Word::Dash).then_some(()))?;
            let last = day(reader)?;
            reader.eat(Word::Of);
            let month = reader.month()?;
            Some((first, last, month, reader.year()))
        });
        let Some((first, last, month, year)) = found else { return Ok(false) };
        let end = match year {
            Some(year) => Date::new(year, month, last).ok(),
            None => next_time(month, last, self.now.date()),
        };
        let end = end.ok_or_else(|| no_such_day(last, month, year))?;
        let start = Date::new(end.year(), month, first).ok().filter(|&start| start <= end);
        self.draft.from = Some(start.ok_or_else(|| self.unclear())?);
        self.draft.until = Some(end);
        Ok(true)
    }

    /// A single day: a date, `today`, `tomorrow`, `Friday`, `next week`.
    fn day_said(&mut self) -> Result<Option<Date>, Stop> {
        if let Some(date) = self.exact_date()? {
            return Ok(Some(date));
        }
        let today = self.now.date();
        if self.eat(Word::Today) {
            return Ok(Some(today));
        }
        if self.eat(Word::Tomorrow) {
            return Ok(today.tomorrow().ok());
        }
        let before = self.at;
        let next = self.eat(Word::Next);
        if !next {
            self.eat(Word::This);
        }
        if let Some(day) = self.take(|word| if let Word::Weekday(day, _) = word { Some(day) } else { None }) {
            return Ok(Some(coming(today, day, next)));
        }
        if next {
            let unit = self.take(|word| if let Word::Unit(unit, false) = word { Some(unit) } else { None });
            let first = unit.and_then(|unit| this_or_next(today, unit, true)).map(|(first, _)| first);
            self.at = if first.is_some() { self.at } else { before };
            return Ok(first);
        }
        let said = self.attempt(|reader| {
            let number = |word| match word {
                Word::Number(day @ 1..=31, _) | Word::Ordinal(day @ 1..=31) => Some(day as i8),
                _ => None,
            };
            if let Some(month) = reader.month() {
                return Some((month, reader.take(number)?));
            }
            let day = reader.take(number)?;
            reader.eat(Word::Of);
            Some((reader.month()?, day))
        });
        let Some((month, day)) = said else { return Ok(None) };
        let year = self.year();
        let date = match year {
            Some(year) => Date::new(year, month, day).ok(),
            None => next_time(month, day, today),
        };
        date.map(Some).ok_or_else(|| no_such_day(day, month, year).into())
    }

    /// `next Friday`, `this week`, `the next 5 days`, `next month`, `this evening`.
    pub fn next_or_this(&mut self, every: bool) -> Step {
        let before = self.at;
        let next = self.eat(Word::Next);
        if every || (!next && !self.eat(Word::This)) {
            self.at = before;
            return Ok(false);
        }
        if next && self.count_of_long_units() {
            return Ok(true);
        }
        let today = self.now.date();
        if let Some(day) =
            self.take(|word| if let Word::Weekday(day, false) = word { Some(day) } else { None })
        {
            self.more_days()?;
            let date = coming(today, day, next);
            if next && let Ok(other) = date.checked_add(7.days()) {
                self.note(format!("Read as {}, not {}.", super::say::date(date), super::say::date(other)));
            }
            self.draft.dates.push(Said::Exact(date));
            return Ok(true);
        }
        if !next && matches!(self.peek(0), Some(Word::Part(_))) {
            self.more_days()?;
            self.draft.dates.push(Said::Exact(today));
            return Ok(true);
        }
        let unit = self.take(|word| if let Word::Unit(unit, false) = word { Some(unit) } else { None });
        if next && unit == Some(Unit::Day) {
            self.more_days()?;
            self.draft.dates.extend(today.tomorrow().ok().map(Said::Exact));
            return Ok(true);
        }
        let Some((first, last)) = unit.and_then(|unit| this_or_next(today, unit, next)) else {
            self.at = before;
            return Ok(false);
        };
        self.draft.from = Some(first.max(today));
        self.draft.until = Some(last);
        Ok(true)
    }
}

/// The nearest such day, from today or from tomorrow on.
fn coming(today: Date, day: Weekday, not_today: bool) -> Date {
    let days = i64::from(today.weekday().until(day));
    today.saturating_add((if days == 0 && not_today { 7 } else { days }).days())
}

/// The first and the last day of this week, month or year, or of the next one.
fn this_or_next(today: Date, unit: Unit, next: bool) -> Option<(Date, Date)> {
    let next = i64::from(next);
    match unit {
        Unit::Week => {
            let back = i64::from(today.weekday().to_monday_zero_offset());
            let first = today.checked_add((next * 7 - back).days()).ok()?;
            Some((first, first.checked_add(6.days()).ok()?))
        }
        Unit::Month => {
            let first = today.first_of_month().checked_add(next.months()).ok()?;
            Some((first, first.last_of_month()))
        }
        Unit::Year => {
            let first = today.first_of_year().checked_add(next.years()).ok()?;
            Some((first, first.last_of_year()))
        }
        _ => None,
    }
}
