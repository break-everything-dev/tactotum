//! Days that are counted: `the 1st and 15th`, `the last Friday of the month`, `the first Monday of every quarter`.

use jiff::civil::Weekday;

use super::Misunderstood;
use super::parts::{MonthDay, Months, Nth, Weekdays, What};
use super::reader::{Reader, Step, Stop};
use super::words::{Unit, Word};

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
    /// `the 1st and 15th`, `the last Friday of the month`, `the first Monday of every quarter`.
    pub fn counted_days(&mut self, every: bool) -> Step {
        let mut days: Vec<(Nth, Option<What>)> = Vec::new();
        let mut too_many = false;
        loop {
            let mut group = Vec::new();
            let begins = self.at;
            while let Some(nth) = self.take(|word| match word {
                Word::Ordinal(count @ 1..=31) => Some(Nth::From(count as u8)),
                Word::Last => Some(Nth::Last),
                _ => None,
            }) {
                group.push(nth);
                // In "the 1st and the first Monday", the 1st is a date: nobody writes the same thing in two ways.
                let another = self.attempt(|reader| {
                    reader.another_ordinal().then_some(())?;
                    (reader.is_in_digits(reader.at) == reader.is_in_digits(begins)).then_some(())
                });
                if another.is_none() {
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

    /// `1st` and not `first`.
    fn is_in_digits(&self, at: usize) -> bool {
        self.tokens
            .get(at)
            .is_some_and(|token| token.written.starts_with(|first: char| first.is_ascii_digit()))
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
        if self.eat(Word::WeekendDay) {
            self.take(|word| matches!(word, Word::Unit(Unit::Day, _)).then_some(()));
            return Some(Noun::What(What::Weekend));
        }
        self.take(|word| match word {
            Word::Unit(Unit::Day, _) => Some(Noun::Day),
            Word::Weekday(day, _) => Some(Noun::What(What::Day(day))),
            Word::WorkingDay => Some(Noun::What(What::Working)),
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
}
