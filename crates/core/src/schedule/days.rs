//! Which days: `every other Tuesday`, `the 1st and 15th`, `last Friday of the month`, `3 March`, `tomorrow`.

use jiff::civil::{Date, Weekday};

use super::Misunderstood;
use super::parts::{MonthDay, Months, Nth, Weekdays, What};
use super::reader::{Reader, Said, Step, Stop};
use super::words::{Part, Unit, Word};

/// What "of" is followed by.
enum Of {
    Nothing,
    Month,
    Quarter,
    Year,
    Week,
    Named(Months),
}

/// The days that an ordinal is followed by.
enum Noun {
    Day,
    What(What),
}

const FIRST_OF_QUARTERS: [i8; 4] = [1, 4, 7, 10];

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

    /// `the 1st and 15th`, `the last Friday of the month`, `the first Monday of every quarter`.
    fn counted_days(&mut self, every: bool) -> Step {
        let mut days: Vec<(Nth, Option<What>)> = Vec::new();
        let mut too_many = false;
        loop {
            let mut group = Vec::new();
            while let Some(nth) = self.take(|word| match word {
                Word::Ordinal(count @ 1..=31) => Some(Nth::From(count as u8)),
                Word::Last => Some(Nth::Last),
                _ => None,
            }) {
                group.push(nth);
                if !self.another_ordinal() {
                    break;
                }
            }
            if group.is_empty() {
                break;
            }
            // "The second last" is neither the second nor the last.
            if matches!(self.peek(0), Some(Word::Ordinal(_) | Word::Last)) {
                return Err(self.unclear().into());
            }
            match self.noun() {
                None | Some(Noun::Day) => days.extend(group.into_iter().map(|nth| (nth, None))),
                Some(Noun::What(what)) => {
                    too_many |= group.iter().any(|nth| matches!(nth, Nth::From(6..)));
                    days.extend(group.into_iter().map(|nth| (nth, Some(what))));
                }
            }
            if !self.another_ordinal() {
                break;
            }
        }
        if days.is_empty() {
            return Ok(false);
        }
        if too_many {
            return Err(Misunderstood::new(
                "No month has more than five of the same day.",
                "Say it like “the second Friday of the month”.",
            )
            .into());
        }
        let of = self.of()?;
        if let ([(Nth::From(count @ 2..), Some(What::Day(day)))], Of::Nothing, true) =
            (days.as_slice(), &of, every)
        {
            return self.every_third_friday(u32::from(*count), *day);
        }
        self.add_counted(&days, &of)?;
        Ok(true)
    }

    /// Goes to the next "2nd" or "last" of a list, if there is one.
    fn another_ordinal(&mut self) -> bool {
        self.attempt(|reader| {
            reader.joined().then_some(())?;
            reader.skip(&[Word::On, Word::The]);
            matches!(reader.peek(0), Some(Word::Ordinal(_) | Word::Last)).then_some(())
        })
        .is_some()
    }

    fn noun(&mut self) -> Option<Noun> {
        if self.eat(Word::Working) {
            self.take(|word| matches!(word, Word::Unit(Unit::Day, _)).then_some(()));
            return Some(Noun::What(What::Working));
        }
        self.take(|word| match word {
            Word::Unit(Unit::Day, _) => Some(Noun::Day),
            Word::Weekday(day, _) => Some(Noun::What(What::Day(day))),
            Word::WorkingDay => Some(Noun::What(What::Working)),
            Word::WeekendDay => Some(Noun::What(What::Weekend)),
            _ => None,
        })
    }

    /// "Every third Friday" is said for both, but more often for every three weeks.
    fn every_third_friday(&mut self, count: u32, day: Weekday) -> Step {
        self.add_weekdays(Weekdays::one(day))?;
        self.draft.rhythm = Some((count, Unit::Week));
        let (ordinal, name) = (super::say::ordinal(count), super::say::weekday(day));
        self.note(format!(
            "Read as every {count} weeks. For the {ordinal} {name} of each month, say “on the {ordinal} {name} of the \
             month”."
        ));
        Ok(true)
    }

    /// `of the month`, `of every quarter`, `of January and July`, `of every other month`.
    fn of(&mut self) -> Result<Of, Stop> {
        let before = self.at;
        let said = self.eat(Word::Of) || self.eat(Word::In);
        self.skip(&[Word::The, Word::A]);
        let every = self.eat(Word::Every);
        if every {
            self.draft.repeats = true;
            let count = self.take(|word| match word {
                Word::Other => Some(2),
                Word::Number(count, _) | Word::Ordinal(count) => Some(count),
                _ => None,
            });
            if let Some(count) = count {
                if !self.eat(Word::Unit(Unit::Month, false)) && !self.eat(Word::Unit(Unit::Month, true)) {
                    return Err(self.unclear().into());
                }
                self.draft.rhythm = Some((count, Unit::Month));
                return Ok(Of::Month);
            }
        }
        if said || every {
            let unit = self.take(|word| match word {
                Word::Unit(Unit::Month, _) => Some(Of::Month),
                Word::Unit(Unit::Quarter, _) => Some(Of::Quarter),
                Word::Unit(Unit::Year, _) => Some(Of::Year),
                Word::Unit(Unit::Week, _) => Some(Of::Week),
                _ => None,
            });
            if let Some(unit) = unit {
                return Ok(unit);
            }
        }
        if let Some(months) = self.month_list() {
            return Ok(Of::Named(months));
        }
        self.at = before;
        Ok(Of::Nothing)
    }

    fn add_counted(&mut self, days: &[(Nth, Option<What>)], of: &Of) -> Result<(), Stop> {
        self.more_days()?;
        let last = days.iter().filter(|(nth, _)| *nth == Nth::Last).count();
        let months = match of {
            Of::Nothing | Of::Month => None,
            Of::Named(months) => Some(*months),
            Of::Week => return self.add_day_of_week(days),
            Of::Quarter | Of::Year if last > 0 && last < days.len() => {
                return Err(Misunderstood::new(
                    "The first and the last day are in different months here.",
                    "Separate them with a semicolon: “first day of the quarter at 9; last day of the quarter at 9”.",
                )
                .into());
            }
            Of::Quarter if last > 0 => Some(Months::every(3, 3)),
            Of::Quarter => Some(Months::every(3, FIRST_OF_QUARTERS[0])),
            Of::Year if last > 0 => Some(Months::one(12)),
            Of::Year => Some(Months::one(1)),
        };
        if matches!(of, Of::Quarter | Of::Year) {
            self.draft.repeats = true;
        }
        // "The 3rd of March" is a date like "3 March".
        if let (Of::Named(named), [(Nth::From(day), None)]) = (of, days)
            && named.count() == 1
            && let Some(month) = named.iter().next()
        {
            return self.add_dates(month, &[day.cast_signed()]);
        }
        if let Of::Named(named) = of
            && named.count() == 1
            && days.iter().all(|(nth, what)| what.is_none() && *nth != Nth::Last)
            && let Some(month) = named.iter().next()
        {
            let days: Vec<i8> = days
                .iter()
                .filter_map(|(nth, _)| if let Nth::From(day) = nth { Some(day.cast_signed()) } else { None })
                .collect();
            return self.add_dates(month, &days);
        }
        for &(nth, what) in days {
            self.draft.month_days.push(match (nth, what) {
                (Nth::Last, None) => MonthDay::Last,
                (Nth::From(day), None) => MonthDay::Day(day.cast_signed()),
                (nth, Some(what)) => MonthDay::Nth(nth, what),
            });
        }
        if let Some(months) = months {
            self.draft.months = Some(self.draft.months.map_or(months, |other| other.and(months)));
        }
        Ok(())
    }

    /// The first day of the week is Monday here, as in most of the world.
    fn add_day_of_week(&mut self, days: &[(Nth, Option<What>)]) -> Result<(), Stop> {
        for &(nth, what) in days {
            let day = match (nth, what) {
                (Nth::From(count @ 1..=7), None) | (Nth::From(count @ 1..=5), Some(What::Working)) => {
                    count.cast_signed() - 1
                }
                (Nth::Last, None) => 6,
                (Nth::Last, Some(What::Working)) => 4,
                _ => return Err(self.unclear().into()),
            };
            let day = Weekday::from_monday_zero_offset(day).map_err(|_| self.unclear())?;
            self.draft.weekdays = self.draft.weekdays.and(Weekdays::one(day));
            self.note(format!("The week begins on Monday here, so this is {}.", super::say::weekday(day)));
        }
        self.draft.repeats = true;
        Ok(())
    }

    /// `3 March 2027`, `March 3 and 5`, `in July`, `today`.
    fn date_clause(&mut self, every: bool) -> Step {
        if self.eat(Word::Tonight) {
            self.draft.part = Some(Part::Night);
            return self.add_exact(self.now.date());
        }
        if self.eat(Word::Today) {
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

    fn add_dates(&mut self, month: i8, days: &[i8]) -> Result<(), Stop> {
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
