//! Days of the week, days of the month, months.

use jiff::civil::{Date, Weekday};

/// Some days of the week.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Weekdays(u8);

impl Weekdays {
    /// None.
    pub const NONE: Self = Self(0);
    /// Monday to Friday.
    pub const WORKING: Self = Self(0b001_1111);
    /// Saturday and Sunday.
    pub const WEEKEND: Self = Self(0b110_0000);
    /// The whole week.
    pub const ALL: Self = Self(0b111_1111);

    /// Just one.
    pub fn one(day: Weekday) -> Self {
        Self(1 << day.to_monday_zero_offset())
    }

    /// From one day to another, both included, over Sunday if need be.
    pub fn range(first: Weekday, last: Weekday) -> Self {
        let mut days = Self::one(first);
        let mut day = first;
        while day != last {
            day = day.next();
            days = days.and(Self::one(day));
        }
        days
    }

    /// These and those.
    #[must_use]
    pub const fn and(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// These without those.
    #[must_use]
    pub const fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    /// The day after each of them.
    #[must_use]
    pub const fn day_after(self) -> Self {
        Self(((self.0 << 1) | (self.0 >> 6)) & Self::ALL.0)
    }

    /// It is one of them.
    pub fn contains(self, day: Weekday) -> bool {
        self.0 & Self::one(day).0 != 0
    }

    /// There are none.
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// How many there are.
    pub const fn count(self) -> u32 {
        self.0.count_ones()
    }

    /// From Monday on.
    pub fn iter(self) -> impl Iterator<Item = Weekday> {
        (0..7)
            .filter_map(|offset| Weekday::from_monday_zero_offset(offset).ok())
            .filter(move |&day| self.contains(day))
    }
}

/// Some months of the year.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Months(u16);

impl Default for Months {
    fn default() -> Self {
        Self::ALL
    }
}

impl Months {
    /// None.
    pub const NONE: Self = Self(0);
    /// The whole year.
    pub const ALL: Self = Self(0b1111_1111_1111);

    /// Just one, from 1 to 12.
    pub const fn one(month: i8) -> Self {
        Self(1 << (month - 1))
    }

    /// From one to another, both included, over December if need be.
    pub fn range(first: i8, last: i8) -> Self {
        let mut months = Self::one(first);
        let mut month = first;
        while month != last {
            month = month % 12 + 1;
            months = months.and(Self::one(month));
        }
        months
    }

    /// Every so many months, counted from one of them. The number has to divide twelve.
    pub fn every(step: u32, from: i8) -> Self {
        (0..12u32).filter(|offset| offset % step == 0).fold(Self::NONE, |months, offset| {
            months.and(Self::one(((from - 1) as u32 + offset) as i8 % 12 + 1))
        })
    }

    /// These and those.
    #[must_use]
    pub const fn and(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Those that are in both.
    #[must_use]
    pub const fn both(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    /// It is one of them.
    pub const fn contains(self, month: i8) -> bool {
        self.0 & Self::one(month).0 != 0
    }

    /// There are none.
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// How many there are.
    pub const fn count(self) -> u32 {
        self.0.count_ones()
    }

    /// From January on.
    pub fn iter(self) -> impl Iterator<Item = i8> {
        (1..=12).filter(move |&month| self.contains(month))
    }
}

/// Counted from the beginning of the month, or the last one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Nth {
    /// The first to the fifth.
    From(u8),
    /// The last.
    Last,
}

/// What is counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum What {
    /// Days with this name.
    Day(Weekday),
    /// Days from Monday to Friday.
    Working,
    /// Saturdays and Sundays.
    Weekend,
}

impl What {
    /// These days of the week.
    pub fn weekdays(self) -> Weekdays {
        match self {
            Self::Day(day) => Weekdays::one(day),
            Self::Working => Weekdays::WORKING,
            Self::Weekend => Weekdays::WEEKEND,
        }
    }
}

/// A day of the month.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MonthDay {
    /// From 1 to 31.
    Day(i8),
    /// The last one, whichever it is.
    Last,
    /// Such as the second Tuesday.
    Nth(Nth, What),
}

impl MonthDay {
    /// Whether a date is that day of its month.
    pub fn is(self, date: Date) -> bool {
        match self {
            Self::Day(day) => date.day() == day,
            Self::Last => date.day() == date.days_in_month(),
            Self::Nth(nth, what) => {
                let days = what.weekdays();
                if !days.contains(date.weekday()) {
                    return false;
                }
                let is_one = |day: i8| {
                    let first = date.first_of_month().weekday();
                    days.contains(first.wrapping_add(day - 1))
                };
                match nth {
                    Nth::From(count) => {
                        (1..=date.day()).filter(|&day| is_one(day)).count() == usize::from(count)
                    }
                    Nth::Last => !(date.day() + 1..=date.days_in_month()).any(is_one),
                }
            }
        }
    }

    /// In which order they are said. Counted weekdays come first: "the 1st and first Monday" would be two Mondays.
    pub(super) fn order(self) -> (u8, u8, i8) {
        match self {
            Self::Nth(nth, what) => {
                let what = match what {
                    What::Day(day) => day.to_monday_zero_offset(),
                    What::Working => 7,
                    What::Weekend => 8,
                };
                (0, if let Nth::From(count) = nth { count } else { 9 }, what)
            }
            Self::Day(day) => (1, 0, day),
            Self::Last => (2, 0, 0),
        }
    }
}
