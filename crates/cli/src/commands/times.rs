//! When things happen: what is due next, leaving something out, putting it off, and pausing everything.

use jiff::Timestamp;
use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use tactotum_core::schedule::{Named, read_named};
use tactotum_core::task::TaskId;
use tactotum_core::text::plain;
use tactotum_protocol::{Due, Reply, Request, Skip};

use super::{Desk, Done, strange};
use crate::client::Trouble;
use crate::show;

/// So far a time can be away that is left out.
const DAYS: u32 = 366;
/// So many times in a row are left out at most.
const MOST: u32 = 1000;

impl Desk {
    pub async fn next(&mut self, days: u32) -> Done {
        let due = self.upcoming(days).await?;
        if self.json {
            show::json(&due);
            return Ok(());
        }
        self.greet().await?;
        if due.is_empty() {
            show::line(format!("Nothing is due within {days} days."));
        } else {
            show::table(&due.iter().map(show::due_row).collect::<Vec<_>>());
        }
        Ok(())
    }

    /// First what went wrong while nobody was looking, and whether anything happens at all.
    pub async fn greet(&mut self) -> Done {
        let Reply::Status(status) = self.client.ask(Request::Status).await? else { return Err(strange()) };
        let went_wrong = show::attention(&status.attention);
        let paused = show::paused(status.paused, status.paused_until);
        if went_wrong | paused {
            show::line("");
        }
        Ok(())
    }

    pub async fn skip(&mut self, task: &str, which: String) -> Done {
        let task = self.task(task).await?.task;
        let which = which.trim().to_lowercase();
        if which == "today" {
            self.leave_out(&task.id, Skip::Today).await?;
        } else if which.is_empty() || which.chars().all(|letter| letter.is_ascii_digit()) {
            let times = if which.is_empty() { Some(1) } else { which.parse().ok() };
            let times = times.filter(|times| (1..=MOST).contains(times));
            let times = times.ok_or_else(|| Trouble::new(format!("Say a number from 1 to {MOST}."), None))?;
            self.leave_out(&task.id, Skip::Next(times)).await?;
        } else {
            let times = self.named_times(&task.id, &task.title, &which, false).await?;
            for &at in &times {
                self.leave_out(&task.id, Skip::At(at)).await?;
            }
            if !self.json {
                show::line(format!("“{}” is left out {}.", task.title, all(&times)));
            }
        }
        self.say_next(&task.id, &task.title).await
    }

    async fn leave_out(&mut self, task: &TaskId, how: Skip) -> Done {
        self.client.ask(Request::Skip { task: task.clone(), how }).await?;
        Ok(())
    }

    pub async fn later(&mut self, task: &str, minutes: Option<u32>) -> Done {
        let task = self.task(task).await?.task;
        self.client.ask(Request::Later { task: task.id.clone(), minutes }).await?;
        self.say_next(&task.id, &task.title).await
    }

    pub async fn unskip(&mut self, task: &str, which: &str) -> Done {
        let task = self.task(task).await?.task;
        if which.trim().is_empty() {
            self.client.ask(Request::Unskip { task: task.id.clone(), at: None }).await?;
        } else {
            for at in self.named_times(&task.id, &task.title, which, true).await? {
                self.client.ask(Request::Unskip { task: task.id.clone(), at: Some(at) }).await?;
            }
        }
        self.say_next(&task.id, &task.title).await
    }

    /// The times of a task that are meant by a day or a time.
    async fn named_times(
        &mut self,
        task: &TaskId,
        title: &str,
        which: &str,
        skipped: bool,
    ) -> Result<Vec<Timestamp>, Trouble> {
        let zone = TimeZone::system();
        let named = named(which, &zone)?;
        let due = self.upcoming(DAYS).await?;
        let times = meant(&due, task, skipped, named, &zone);
        if !times.is_empty() {
            return Ok(times);
        }
        let when = match named {
            Named::Day(day) => show::day(day),
            Named::Time(time) => zone.to_timestamp(time).map(show::when).unwrap_or_default(),
        };
        let what = match skipped {
            true => "is not left out",
            false if meant(&due, task, true, named, &zone).is_empty() => "is not due",
            false => "is left out already",
        };
        let hint = "“tactotum next” shows when everything is due.";
        Err(Trouble::new(format!("“{}” {what} {when}.", plain(title, 80)), hint))
    }

    async fn upcoming(&mut self, days: u32) -> Result<Vec<Due>, Trouble> {
        match self.client.ask(Request::Upcoming { days }).await? {
            Reply::Upcoming(due) => Ok(due),
            _ => Err(strange()),
        }
    }

    /// When a task really runs next.
    async fn say_next(&mut self, task: &TaskId, title: &str) -> Done {
        let due = self.upcoming(DAYS).await?;
        let next = due.into_iter().find(|due| due.task == *task && !due.skipped);
        if self.json {
            show::json(&next);
        } else if let Some(next) = next {
            show::line(format!("“{title}” runs next {}.", show::when(next.at)));
        } else {
            show::line(format!("“{title}” does not run any more within a year."));
        }
        Ok(())
    }

    pub async fn pause(&mut self, until: &str) -> Done {
        if until.trim().is_empty() {
            let said = "Nothing starts by itself any more. “tactotum resume” ends this.";
            return self.just_do(Request::Pause { paused: true, until: None }, said).await;
        }
        let zone = TimeZone::system();
        let until = match named(until, &zone)? {
            Named::Day(day) if day <= today(&zone) => {
                return Err(Trouble::new(
                    "Today has begun already.",
                    "Say at what time, such as “18:00”, or name a day that is still to come.",
                ));
            }
            Named::Day(day) => day.to_datetime(jiff::civil::Time::midnight()),
            Named::Time(time) => time,
        };
        let until = zone.to_timestamp(until).map_err(|_| Trouble::new("There is no such time.", None))?;
        let said = format!(
            "Nothing starts by itself until {}. “tactotum resume” ends this earlier.",
            show::when(until)
        );
        self.just_do(Request::Pause { paused: true, until: Some(until) }, said).await
    }

    pub async fn resume(&mut self) -> Done {
        let said = "Tasks start by themselves again. What was due meanwhile is not made up for.";
        self.just_do(Request::Pause { paused: false, until: None }, said).await
    }
}

fn today(zone: &TimeZone) -> Date {
    zone.to_datetime(Timestamp::now()).date()
}

/// A day or a time in the words of somebody who types.
fn named(text: &str, zone: &TimeZone) -> Result<Named, Trouble> {
    let now: DateTime = zone.to_datetime(Timestamp::now());
    read_named(text, now).map_err(|wrong| {
        Trouble::Failed(tactotum_protocol::Failure { what: wrong.what, hint: Some(wrong.hint) })
    })
}

/// Which times of a task are on this day, or at this time to the minute.
fn meant(due: &[Due], task: &TaskId, skipped: bool, named: Named, zone: &TimeZone) -> Vec<Timestamp> {
    let is_meant = |at: Timestamp| {
        let at = zone.to_datetime(at);
        match named {
            Named::Day(day) => at.date() == day,
            Named::Time(time) => {
                (at.date(), at.hour(), at.minute()) == (time.date(), time.hour(), time.minute())
            }
        }
    };
    let of_this_task = due.iter().filter(|due| due.task == *task && due.skipped == skipped);
    of_this_task.map(|due| due.at).filter(|&at| is_meant(at)).collect()
}

/// `tomorrow at 9:00`, or `tomorrow at 9:00 and 6 more times until tomorrow at 21:00`
fn all(times: &[Timestamp]) -> String {
    match times {
        [] => String::new(),
        [only] => show::when(*only),
        [first, second] => format!("{} and {}", show::when(*first), show::when(*second)),
        [first, .., last] => {
            format!("{} times from {} until {}", times.len(), show::when(*first), show::when(*last))
        }
    }
}
