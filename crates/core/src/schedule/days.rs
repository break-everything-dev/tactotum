//! Which days: `every other Tuesday`, `the 1st and 15th`, `last Friday of the month`, `3 March`, `tomorrow`.

use jiff::civil::{Date, Weekday};

use super::Misunderstood;
use super::parts::{Months, Weekdays};
use super::reader::{Reader, Said, Step, Stop};
use super::words::{Part, Unit, Word};

impl Reader<'_> {
    /// Anything that says which days.
    pub fn day(&mut self) -> Step {
        let before = self.at;
        self.skip(&[Word::On, Word::The]);
        let every = self.eat(Word::Every);
        self.skip(&[Word::Nothing, Word::The]);
        let found = self.next_or_this(every)?
            || self.rhythm(every)?
            || self.except()?
            || self.weekday_clause(every)?
            || self.date_clause(every)?
            || self.counted_days(every)?
            || self.part_of_day(every)?;
        if found {
            self.draft.repeats |= every;
        } else {
            self.at = before;
            if every {
                self.at += 1;
                return Err(self.unclear().into());
            }
        }
        Ok(found)
    }

    /// To be called before days are added: after a time has been said, they belong to another one.
    pub fn more_days(&self) -> Result<(), Stop> {
        if self.draft.has_days() && self.draft.has_times() { Err(Stop::Mixed) } else { Ok(()) }
    }

    /// `every 3 days`, `every other week`, `monthly`.
    fn rhythm(&mut self, every: bool) -> Step {
        let found = self.attempt(|reader| {
            if let Some(rhythm) = reader
                .take(|word| if let Word::Rhythm(count, unit) = word { Some((count, unit)) } else { None })
            {
                return matches!(rhythm.1, Unit::Day | Unit::Week | Unit::Month | Unit::Quarter | Unit::Year)
                    .then_some((rhythm, false));
            }
            if !every {
                return None;
            }
            let (count, counted) = reader
                .take(|word| match word {
                    Word::Number(count, _) => Some((count, false)),
                    Word::Ordinal(count) => Some((count, true)),
                    Word::Other => Some((2, false)),
                    _ => None,
                })
                .unwrap_or((1, false));
            let unit = reader.take(|word| match word {
                Word::Unit(Unit::Second | Unit::Minute | Unit::Hour, _) => None,
                Word::Unit(unit, _) => Some(unit),
                _ => None,
            })?;
            // "Every first day of the month" counts days, and is not a rhythm.
            (count > 0 && reader.peek(0) != Some(Word::Of)).then_some(((count, unit), counted))
        });
        let Some((rhythm, counted)) = found else { return Ok(false) };
        if rhythm.1 == Unit::Day {
            self.more_days()?;
            if counted && rhythm.0 > 2 {
                let count = rhythm.0;
                let ordinal = super::say::ordinal(count);
                self.note(format!(
                    "Read as every {count} days. For the {ordinal} day of each month, say “on the {ordinal}”."
                ));
            }
        }
        if self.draft.rhythm.is_some_and(|other| other != rhythm) {
            return Err(Stop::Mixed);
        }
        self.draft.rhythm = Some(rhythm);
        self.draft.repeats = true;
        Ok(true)
    }

    /// `except Sundays`, `but not on Wednesday`.
    fn except(&mut self) -> Step {
        if !self.eat(Word::Except) {
            return Ok(false);
        }
        self.skip(&[Word::Except, Word::On, Word::The, Word::For, Word::Every]);
        let Some((days, _)) = self.weekday_list() else {
            return Err(Misunderstood::new(
                "Only days of the week can be left out here.",
                "Say it like “every day except Sunday at 9”. A single time can be skipped when it comes near.",
            )
            .into());
        };
        self.draft.except = self.draft.except.and(days);
        Ok(true)
    }

    /// `weekdays`, `Mon, Wed and Fri`, `every other Tuesday`, `Monday to Friday`.
    fn weekday_clause(&mut self, every: bool) -> Step {
        let before = self.at;
        let other = every && self.eat(Word::Other);
        let Some((days, several)) = self.weekday_list() else {
            self.at = before;
            return Ok(false);
        };
        if self.peek(0) == Some(Word::Or) {
            return Err(self.unclear().into());
        }
        self.add_weekdays(days)?;
        self.draft.repeats |= several;
        if other {
            if days == Weekdays::WORKING {
                return Err(Misunderstood::new(
                    "“Every other weekday” can mean several things.",
                    "Name the days, such as “Monday, Wednesday and Friday”.",
                )
                .into());
            }
            self.draft.rhythm = Some((2, Unit::Week));
        }
        Ok(true)
    }

    pub fn add_weekdays(&mut self, days: Weekdays) -> Result<(), Stop> {
        self.more_days()?;
        self.draft.weekdays = self.draft.weekdays.and(days);
        Ok(())
    }

    /// Days of the week and whether they were said in the plural.
    pub fn weekday_list(&mut self) -> Option<(Weekdays, bool)> {
        let (mut days, mut several) = self.weekday_range()?;
        while let Some((more, plural)) = self.attempt(|reader| {
            reader.joined();
            reader.skip(&[Word::On, Word::Every]);
            reader.weekday_range()
        }) {
            days = days.and(more);
            several |= plural;
        }
        Some((days, several))
    }

    fn weekday_range(&mut self) -> Option<(Weekdays, bool)> {
        if self.eat(Word::WorkingDay) {
            return Some((Weekdays::WORKING, true));
        }
        if self.eat(Word::WeekendDay) {
            return Some((Weekdays::WEEKEND, true));
        }
        if let Some(days) = self.attempt(|reader| {
            let days = if reader.eat(Word::Working) { Weekdays::WORKING } else { return None };
            reader.take(|word| matches!(word, Word::Unit(Unit::Day, _)).then_some(days))
        }) {
            return Some((days, true));
        }
        let (first, plural) = self.weekday()?;
        let last = self.attempt(|reader| {
            let joins = [Word::To, Word::Until, Word::Dash];
            reader.take(|word| joins.contains(&word).then_some(()))?;
            reader.weekday()
        });
        Some(last.map_or((Weekdays::one(first), plural), |(last, _)| (Weekdays::range(first, last), true)))
    }

    fn weekday(&mut self) -> Option<(Weekday, bool)> {
        self.take(|word| if let Word::Weekday(day, plural) = word { Some((day, plural)) } else { None })
    }

    /// `3 March 2027`, `March 3 and 5`, `in July`, `today`.
    fn date_clause(&mut self, every: bool) -> Step {
        if self.eat(Word::Tonight) {
            self.draft.part = Some(Part::Night);
            return self.add_exact(self.now.date());
        }
        if self.eat(Word::Today) {
            self.draft.today = true;
            return self.add_exact(self.now.date());
        }
        if self.eat(Word::Tomorrow) {
            return self.add_exact(self.now.date().saturating_add(jiff::Span::new().days(1)));
        }
        if let Some(date) = self.exact_date()? {
            return self.add_exact(date);
        }
        // 1, 5 and 9 March
        let numbers = self.attempt(|reader| {
            let mut days = vec![reader.day_number()?];
            while let Some(day) =
                reader.attempt(|reader| reader.joined().then_some(()).and_then(|()| reader.day_number()))
            {
                days.push(day);
            }
            reader.eat(Word::Of);
            let month = reader.month()?;
            // "The 1st of January and July" is no single date.
            let another = reader.attempt(|reader| {
                reader.joined().then(|| reader.month())??;
                (!matches!(reader.peek(0), Some(Word::Number(..) | Word::Ordinal(_)))).then_some(())
            });
            another.is_none().then_some((month, days))
        });
        if let Some((month, days)) = numbers {
            self.add_dates(month, &days)?;
            return Ok(true);
        }
        // March 3 and 5
        let month_first = self.attempt(|reader| {
            let month = reader.month()?;
            reader.eat(Word::The);
            let mut days = vec![reader.day_number()?];
            while let Some(day) = reader.attempt(|reader| {
                reader.joined().then_some(())?;
                let day = reader.day_number()?;
                // In "March 3 and 5 April", 5 belongs to April.
                (!matches!(reader.peek(0), Some(Word::Month(_)))).then_some(day)
            }) {
                days.push(day);
            }
            Some((month, days))
        });
        if let Some((month, days)) = month_first {
            self.add_dates(month, &days)?;
            return Ok(true);
        }
        let Some(months) = self.month_list() else { return Ok(false) };
        self.add_months(months, every);
        Ok(true)
    }

    fn add_exact(&mut self, date: Date) -> Step {
        self.more_days()?;
        self.draft.dates.push(Said::Exact(date));
        Ok(true)
    }

    /// `2027-03-03`, `3/4/2027`.
    pub fn exact_date(&mut self) -> Result<Option<Date>, Stop> {
        if let Some(date) = self.take(|word| if let Word::Date(date) = word { Some(date) } else { None }) {
            return Ok(Some(date));
        }
        let Some((first, second, year)) = self.take(|word| {
            if let Word::Slashes(first, second, year) = word { Some((first, second, year)) } else { None }
        }) else {
            return Ok(None);
        };
        let (day, month) = if second > 12 { (second, first) } else { (first, second) };
        let resolve = |day, month| match year {
            Some(year) => Date::new(year, month, day).ok(),
            None => next_time(month, day, self.now.date()),
        };
        let Some(date) = resolve(day, month) else { return Err(no_such_day(day, month, year).into()) };
        if first <= 12
            && second <= 12
            && first != second
            && let Some(other) = resolve(month, day)
        {
            let (read, other) = (super::say::date(date), super::say::date(other));
            self.note(format!("Read as {read}, not {other}. Write the month as a word to be sure."));
        }
        Ok(Some(date))
    }

    fn day_number(&mut self) -> Option<i8> {
        let day = self.take(|word| match word {
            Word::Number(day @ 1..=31, _) | Word::Ordinal(day @ 1..=31) => Some(day as i8),
            _ => None,
        })?;
        // "March 3 pm" is no date, and neither is "June 5 minutes".
        let time =
            matches!(self.peek(0), Some(Word::Am | Word::Pm | Word::Oclock | Word::Unit(..) | Word::Times));
        (!time).then_some(day)
    }

    pub fn month(&mut self) -> Option<i8> {
        self.take(|word| if let Word::Month(month) = word { Some(month) } else { None })
    }

    pub fn year(&mut self) -> Option<i16> {
        self.attempt(|reader| {
            reader.skip(&[Word::Comma, Word::Of]);
            reader.take(|word| match word {
                Word::Number(year @ 2000..=2199, false) => Some(year as i16),
                _ => None,
            })
        })
    }

    /// `June, July and August`, `June to August`.
    pub fn month_list(&mut self) -> Option<Months> {
        let range = |reader: &mut Self| {
            let first = reader.month()?;
            // "March 3" is a date.
            if matches!(reader.peek(0), Some(Word::Ordinal(_))) {
                return None;
            }
            let last = reader.attempt(|reader| {
                let joins = [Word::To, Word::Until, Word::Dash];
                reader.take(|word| joins.contains(&word).then_some(()))?;
                reader.month()
            });
            Some(last.map_or(Months::one(first), |last| Months::range(first, last)))
        };
        let mut months = self.attempt(range)?;
        while let Some(more) =
            self.attempt(|reader| reader.joined().then_some(()).and_then(|()| range(reader)))
        {
            months = months.and(more);
        }
        Some(months)
    }

    pub fn add_dates(&mut self, month: i8, days: &[i8]) -> Result<(), Stop> {
        self.more_days()?;
        let year = self.year();
        for &day in days {
            // 2028 is a leap year.
            if Date::new(year.unwrap_or(2028), month, day).is_err() {
                return Err(no_such_day(day, month, year).into());
            }
            self.draft.dates.push(match year {
                Some(year) => Said::Exact(Date::constant(year, month, day)),
                None => Said::Yearless(month, day),
            });
        }
        Ok(())
    }

    fn add_months(&mut self, months: Months, every: bool) {
        self.draft.repeats |= every;
        if let (1, Some(month), Some(year)) = (months.count(), months.iter().next(), self.year()) {
            let first = Date::constant(year, month, 1);
            (self.draft.from, self.draft.until) = (Some(first), Some(first.last_of_month()));
            return;
        }
        self.draft.months = Some(self.draft.months.map_or(months, |other| other.and(months)));
    }

    /// `Monday morning`, `every evening`.
    fn part_of_day(&mut self, every: bool) -> Step {
        let Some(part) = self.take(|word| if let Word::Part(part) = word { Some(part) } else { None }) else {
            return Ok(false);
        };
        if self.draft.part.is_some_and(|other| other != part) {
            return Err(Stop::Mixed);
        }
        self.draft.part = Some(part);
        if every && !self.draft.has_days() {
            self.draft.rhythm = Some((1, Unit::Day));
        }
        Ok(true)
    }
}

/// The next time that there is such a day, today included.
pub(super) fn next_time(month: i8, day: i8, today: Date) -> Option<Date> {
    (0..=8).filter_map(|years| Date::new(today.year() + years, month, day).ok()).find(|&date| date >= today)
}

pub(super) fn no_such_day(day: i8, month: i8, year: Option<i16>) -> Misunderstood {
    let month = super::say::month(month).unwrap_or("this month");
    let year = year.map(|year| format!(" {year}")).unwrap_or_default();
    Misunderstood::new(
        format!("There is no {} of {month}{year}.", super::say::ordinal(u32::from(day.unsigned_abs()))),
        "Look at the date again, or say “the last day of the month”.",
    )
}
