//! Says a schedule in one sentence, always the same way.

use std::fmt::{self, Display, Formatter};

use jiff::civil::{Date, Time, Weekday};

use super::parts::{MonthDay, Months, Nth, Weekdays, What};
use super::{Days, Rule, Schedule, Times};

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

impl Display for Schedule {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        for (index, rule) in self.rules.iter().enumerate() {
            if index == 0 {
                write!(f, "{rule}")?;
            } else {
                write!(f, "; {}", in_the_middle(&rule.to_string()))?;
            }
        }
        Ok(())
    }
}

impl Display for Rule {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match &self.times {
            Times::At(times) => {
                let times: Vec<String> = times.iter().map(|&at| time(at)).collect();
                write!(f, "{} at {}", self.days_first(), list(&times))?;
            }
            Times::Every { minutes, window } => {
                match (minutes / 60, minutes % 60) {
                    (0, 1) => f.write_str("Every minute")?,
                    (1, 0) => f.write_str("Every hour")?,
                    (hours, 0) => write!(f, "Every {hours} hours")?,
                    _ => write!(f, "Every {minutes} minutes")?,
                }
                if let Some((first, last)) = window {
                    write!(f, " from {} to {}", time(*first), time(*last))?;
                }
                f.write_str(&self.days_after())?;
            }
        }
        match (self.from, self.until) {
            (Some(from), Some(until)) => write!(f, ", from {} until {}", date(from), date(until)),
            (Some(from), None) => write!(f, ", from {}", date(from)),
            (None, Some(until)) => write!(f, ", until {}", date(until)),
            (None, None) => Ok(()),
        }
    }
}

impl Rule {
    /// `Every other Tuesday`
    fn days_first(&self) -> String {
        let months =
            if self.months == Months::ALL { String::new() } else { format!(" in {}", months(self.months)) };
        match &self.days {
            Days::Every(1) => format!("Every day{months}"),
            Days::Every(2) => format!("Every other day{months}"),
            Days::Every(days) => format!("Every {days} days{months}"),
            Days::Weekly { on, every: 1 } if *on == Weekdays::WORKING => format!("Every weekday{months}"),
            Days::Weekly { on, every: 1 } => format!("Every {}{months}", weekdays(*on)),
            Days::Weekly { on, every: 2 } if on.count() == 1 => {
                format!("Every other {}{months}", weekdays(*on))
            }
            Days::Weekly { on, every } => format!("Every {every} weeks on {}{months}", weekdays(*on)),
            Days::Monthly(days) => self.days_of_months(days),
            Days::Dates(dates) => {
                format!("On {}", list(&dates.iter().map(|&day| date(day)).collect::<Vec<_>>()))
            }
        }
    }

    /// ` on weekdays`, after "every 20 minutes".
    fn days_after(&self) -> String {
        match &self.days {
            Days::Every(1) if self.months == Months::ALL => String::new(),
            Days::Weekly { on, every: 1 } if self.months == Months::ALL => {
                if *on == Weekdays::WORKING {
                    return " on weekdays".to_owned();
                }
                format!(
                    " on {}",
                    list(&on.iter().map(|day| format!("{}s", weekday(day))).collect::<Vec<_>>())
                )
            }
            _ => format!(", {}", in_the_middle(&self.days_first())),
        }
    }

    fn days_of_months(&self, days: &[MonthDay]) -> String {
        let days = list(&days.iter().map(|&day| month_day(day)).collect::<Vec<_>>());
        match self.months.count() {
            12 => format!("On the {days} of every month"),
            1 => format!("Every year on the {days} of {}", months(self.months)),
            _ => format!("On the {days} of {}", months(self.months)),
        }
    }
}

/// `15th`, `last day`, `second Tuesday`
fn month_day(day: MonthDay) -> String {
    let (nth, what) = match day {
        MonthDay::Day(day) => return ordinal(u32::from(day.unsigned_abs())),
        MonthDay::Last => return "last day".to_owned(),
        MonthDay::Nth(nth, what) => (nth, what),
    };
    let nth = match nth {
        Nth::Last => "last",
        Nth::From(1) => "first",
        Nth::From(2) => "second",
        Nth::From(3) => "third",
        Nth::From(4) => "fourth",
        Nth::From(_) => "fifth",
    };
    let what = match what {
        What::Day(day) => weekday(day),
        What::Working => "weekday",
        What::Weekend => "weekend day",
    };
    format!("{nth} {what}")
}

/// Without the capital letter at the beginning.
fn in_the_middle(sentence: &str) -> String {
    let mut letters = sentence.chars();
    letters.next().map_or_else(String::new, |first| format!("{}{}", first.to_lowercase(), letters.as_str()))
}

/// `07:30`
pub(super) fn time(time: Time) -> String {
    format!("{:02}:{:02}", time.hour(), time.minute())
}

/// `3 March 2027`
pub(super) fn date(date: Date) -> String {
    format!("{} {} {}", date.day(), month(date.month()).unwrap_or_default(), date.year())
}

/// `March`
pub(super) fn month(month: i8) -> Option<&'static str> {
    usize::try_from(month - 1).ok().and_then(|index| MONTHS.get(index)).copied()
}

/// `Tuesday`
pub(super) const fn weekday(day: Weekday) -> &'static str {
    match day {
        Weekday::Monday => "Monday",
        Weekday::Tuesday => "Tuesday",
        Weekday::Wednesday => "Wednesday",
        Weekday::Thursday => "Thursday",
        Weekday::Friday => "Friday",
        Weekday::Saturday => "Saturday",
        Weekday::Sunday => "Sunday",
    }
}

/// `1st`
pub(super) fn ordinal(number: u32) -> String {
    let ending = match (number % 10, number % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{number}{ending}")
}

/// `9, 12 and 15`
pub(super) fn list(parts: &[String]) -> String {
    match parts {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

fn weekdays(days: Weekdays) -> String {
    list(&days.iter().map(|day| weekday(day).to_owned()).collect::<Vec<_>>())
}

fn months(months: Months) -> String {
    list(&months.iter().filter_map(month).map(str::to_owned).collect::<Vec<_>>())
}
