//! Settles the times of the day: which half of the day is meant, and what is assumed if nothing was said.

use jiff::civil::{DateTime, Time};

use super::clock::{Clock, shown};
use super::reader::{Draft, Said};
use super::words::{Part, Unit};
use super::{Misunderstood, Times, say};

type Result<T> = std::result::Result<T, Misunderstood>;

/// Minutes.
const DAY: u32 = 24 * 60;

impl Draft {
    /// "Today at 6" is said in the afternoon for the evening.
    pub(super) fn settle_today(&mut self, now: DateTime) {
        if !self.today || self.dates != [Said::Exact(now.date())] || self.part.is_some() {
            return;
        }
        let mut notes = Vec::new();
        for clock in self.times.iter_mut().filter(|clock| !clock.sure) {
            let later = clock.in_the_afternoon();
            if clock.time() <= now.time() && later.time() > now.time() {
                notes.push(format!("{} has passed today, so it is {}.", shown(*clock), shown(later)));
                *clock = later;
            }
        }
        self.notes.append(&mut notes);
    }

    /// The times of the day, and whether they lie in the night after the day that was said.
    pub(super) fn settle_times(&mut self) -> Result<(Times, bool)> {
        if let Some(minutes) = self.interval {
            return self.settle_interval(minutes).map(|times| (times, false));
        }
        if let Some((first, last)) = self.window.take() {
            return self.settle_stretch(first, last).map(|times| (times, false));
        }
        let mut after_midnight = 0;
        let mut times = Vec::new();
        for clock in std::mem::take(&mut self.times) {
            let (settled, next_day) = self.settle_clock(clock)?;
            after_midnight += usize::from(next_day);
            times.push(settled.time());
        }
        if let Some((count, Unit::Day)) = self.count {
            if times.is_empty() {
                times = spread(count, 9 * 60, 21 * 60);
                self.notes.push(format!("No times were given, so they are {}.", all(&times)));
            } else if times.len() != count as usize {
                return Err(Misunderstood::new(
                    format!("It says {count} times a day, and then gives {}.", times.len()),
                    "Leave one of them out, such as “every day at 9 and 21:00”.",
                ));
            }
        }
        if times.is_empty() {
            let time = usual_time(self.part);
            self.notes.push(format!("No time was given, so it is {}.", say::time(time)));
            times.push(time);
        }
        if after_midnight > 0 && after_midnight < times.len() && !self.is_daily() {
            return Err(Misunderstood::new(
                "Some of these times are before midnight, others after it.",
                "Separate them with a semicolon and name both days: “Friday at 23:00; Saturday at 1:00”.",
            ));
        }
        times.sort_unstable();
        times.dedup();
        Ok((Times::At(times), after_midnight > 0 && !self.is_daily()))
    }

    /// No particular day was named.
    pub(super) fn is_daily(&self) -> bool {
        self.weekdays.is_empty() && self.month_days.is_empty() && self.dates.is_empty()
    }

    fn settle_clock(&mut self, clock: Clock) -> Result<(Clock, bool)> {
        if let Some(part) = self.part {
            let (settled, next_day) = clock.in_part(part);
            let hour = settled.minutes / 60;
            let fits = match part {
                Part::Morning => hour <= 12,
                Part::Afternoon => (12..=18).contains(&hour),
                Part::Evening => hour >= 16 || hour == 0,
                Part::Night => !(9..18).contains(&hour),
            };
            if fits {
                return Ok((settled, next_day));
            }
            return Err(Misunderstood::new(
                format!("{} is at another time of the day.", shown(settled)),
                "Leave out “morning” or “evening”, or change the time.",
            ));
        }
        if clock.sure {
            if clock.minutes == 0 && !self.is_daily() {
                self.notes
                    .push("Midnight is where the day begins. For its end, name the day after.".to_owned());
            }
            return Ok((clock, false));
        }
        let hour = clock.minutes / 60;
        // Half past seven is clear enough; "at 8" or "at 3:30" may be in either half of the day.
        if hour != 12 && (clock.bare || hour < 7) {
            let (this, other) = if hour < 5 { ("night", "afternoon") } else { ("morning", "evening") };
            let (read, later) = (shown(clock), shown(clock.in_the_afternoon()));
            self.notes.push(format!("Read as {read} in the {this}. For the {other}, say {later}."));
        }
        Ok((Clock::sure(clock.minutes), false))
    }

    fn settle_interval(&mut self, minutes: u32) -> Result<Times> {
        if !self.times.is_empty() {
            return Err(Misunderstood::new(
                "A time and “every so often” do not go together.",
                "Say from when to when, such as “every 3 hours from 9 to 18”.",
            ));
        }
        if minutes >= DAY {
            return Err(Misunderstood::new(
                "This is a day or more.",
                "Say it in days and give a time, such as “every 2 days at 9”.",
            ));
        }
        let window = if let Some((first, last)) = self.window.take() {
            Some(self.settle_window(first, last)?)
        } else if let Some(part) = self.part {
            let (first, last) = match part {
                Part::Morning => (6, 12),
                Part::Afternoon => (12, 18),
                Part::Evening => (18, 22),
                Part::Night => (22, 6),
            };
            let (first, last) = (Time::constant(first, 0, 0, 0), Time::constant(last, 0, 0, 0));
            self.notes.push(format!("Read as from {} to {}.", say::time(first), say::time(last)));
            Some((first, last))
        } else {
            if !DAY.is_multiple_of(minutes) {
                self.notes.push("It begins anew at midnight each day.".to_owned());
            }
            None
        };
        Ok(Times::Every { minutes: minutes as u16, window })
    }

    fn settle_window(&mut self, first: Option<Clock>, last: Option<Clock>) -> Result<(Time, Time)> {
        let Some(mut first) = first else {
            return Err(Misunderstood::new(
                "It is said when it ends, but not when it begins.",
                "Say both, such as “every hour from 9 to 18”.",
            ));
        };
        if let Some(part) = self.part {
            first = first.in_part(part).0;
        }
        let Some(mut last) = last else {
            self.notes.push("No end was given, so it goes on until midnight.".to_owned());
            return Ok((first.time(), Time::constant(23, 59, 0, 0)));
        };
        if let Some(part) = self.part {
            last = last.in_part(part).0;
        }
        // From 6 to 8 pm: both are in the evening.
        let pm = first.in_the_afternoon();
        if !first.sure && last.later_half == Some(true) && pm.minutes < last.minutes {
            self.notes.push(format!("It begins at {}. For {}, say so.", shown(pm), shown(first)));
            first = pm;
        }
        // From 9 to 5, or to 5:30: the end is in the afternoon. "10:00" with its minutes is meant as it stands.
        let pm = last.in_the_afternoon();
        let open = !last.sure && (last.bare || last.minutes < 10 * 60);
        if open && last.minutes <= first.minutes && pm.minutes > first.minutes {
            self.notes.push(format!("It ends at {}.", shown(pm)));
            last = pm;
        }
        if first.time() == last.time() {
            return Err(Misunderstood::new(
                "It begins and ends at the same time.",
                "Leave the times out if you mean the whole day.",
            ));
        }
        Ok((first.time(), last.time()))
    }

    /// "Between 9 and 10" without "every so often": once, or as often as was said.
    fn settle_stretch(&mut self, first: Option<Clock>, last: Option<Clock>) -> Result<Times> {
        if !self.times.is_empty() {
            return Err(Misunderstood::new(
                "There is a time, and there is a stretch of time.",
                "Give one of them, such as “every day at 9”.",
            ));
        }
        let (first, last) = self.settle_window(first, last)?;
        let Some((count, Unit::Day)) = self.count else {
            self.notes.push(format!("It starts at {}, once.", say::time(first)));
            return Ok(Times::At(vec![first]));
        };
        if last < first {
            return Err(Misunderstood::new(
                "This goes over midnight.",
                "Say how often, such as “every 2 hours from 20:00 to 2:00”.",
            ));
        }
        let minute =
            |time: Time| u32::from(time.hour().unsigned_abs()) * 60 + u32::from(time.minute().unsigned_abs());
        let times = spread(count, minute(first), minute(last));
        self.notes.push(format!("Spread evenly: {}.", all(&times)));
        Ok(Times::At(times))
    }
}

fn usual_time(part: Option<Part>) -> Time {
    let hour = match part {
        None => 9,
        Some(Part::Morning) => 8,
        Some(Part::Afternoon) => 15,
        Some(Part::Evening) => 19,
        Some(Part::Night) => 22,
    };
    Time::constant(hour, 0, 0, 0)
}

/// So many times with the same distance between them, to five minutes.
fn spread(count: u32, first: u32, last: u32) -> Vec<Time> {
    let mut times: Vec<Time> = (0..count)
        .map(|index| first + (last - first) * index / (count - 1).max(1))
        .map(|minutes| if minutes == first || minutes == last { minutes } else { minutes / 5 * 5 })
        .map(|minutes| Clock::sure(minutes).time())
        .collect();
    times.dedup();
    times
}

fn all(times: &[Time]) -> String {
    say::list(&times.iter().map(|&time| say::time(time)).collect::<Vec<_>>())
}
