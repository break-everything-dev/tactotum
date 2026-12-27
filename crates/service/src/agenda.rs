//! What is due when. Knows the schedules, what was skipped and put off, and what has been dealt with already.
//!
//! It is told the time and does not wait for anything, so a week with a sleeping laptop and a change of the clocks is
//! tested in no time.

use std::collections::BTreeMap;

use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use tactotum_core::schedule::Schedule;
use tactotum_core::task::TaskId;
use tactotum_protocol::{Due, Skip};
use tactotum_store::{Marks, Postponed};

/// Whoever is reminded of the same task more often than this stops reading it.
const TOO_OFTEN: SignedDuration = SignedDuration::from_mins(30);
/// If something was dealt with that lies further ahead than this, the clock was wrong at that time.
const IMPOSSIBLE: SignedDuration = SignedDuration::from_hours(36);
/// What counts as late: a laptop that wakes up needs a moment.
const ON_TIME: SignedDuration = SignedDuration::from_mins(2);

/// So many single times are remembered to be left out, at most.
const MOST_SKIPPED: usize = 2_000;

/// What the owner has decided for all tasks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rules {
    /// Tell the owner so long before. Zero: do not.
    pub notice: SignedDuration,
    /// Make up for something that is no later than this.
    pub late: SignedDuration,
}

/// Something that the clock brings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// It is time for the notice.
    Soon(Due),
    /// It is due. `late`: it should have begun a while ago.
    Start {
        /// What.
        due: Due,
        /// The laptop slept or was off.
        late: bool,
    },
    /// It should have begun so long ago that nobody wants it any more.
    Missed(Due),
}

/// A task with a schedule.
#[derive(Debug, Clone)]
struct Entry {
    title: String,
    schedule: Schedule,
    marks: Marks,
    /// The owner was told about this time.
    told: Option<Timestamp>,
}

/// All tasks with a schedule in force.
#[derive(Debug, Clone, Default)]
pub struct Agenda {
    entries: BTreeMap<TaskId, Entry>,
    paused: Option<Pause>,
}

/// Nothing starts by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pause {
    /// Until then, if somebody has said how long.
    pub until: Option<Timestamp>,
}

impl Pause {
    fn covers(self, at: Timestamp) -> bool {
        self.until.is_none_or(|until| at < until)
    }
}

/// Why a time cannot be left out, or not be put back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoSuchTime {
    /// The task has no schedule in force.
    NoSchedule,
    /// It is not due then.
    NotDue,
    /// Everything is paused then.
    Paused,
}

/// The next time that something is due.
#[derive(Debug, Clone, Copy)]
struct Next {
    /// According to the schedule.
    planned: Timestamp,
    /// When it is due after all.
    at: Timestamp,
    postponed: bool,
}

impl Entry {
    fn next(&self, zone: &TimeZone) -> Option<Next> {
        if let Some(Postponed { from, to }) = self.marks.postponed {
            return Some(Next { planned: from, at: to, postponed: true });
        }
        let planned = self.schedule.after(self.marks.done_until, zone).next()?;
        Some(Next { planned, at: planned, postponed: false })
    }

    /// All times from now on, and whether they are left out.
    fn times(&self, zone: &TimeZone) -> impl Iterator<Item = (Next, bool)> {
        let first = self.next(zone);
        let after = first.map_or(self.marks.done_until, |first| first.planned.max(self.marks.done_until));
        let rest = self.schedule.after(after, zone).map(|at| Next { planned: at, at, postponed: false });
        let all = first.into_iter().chain(rest);
        (0..).zip(all).map(|(before, next)| (next, self.is_skipped(next.planned, before)))
    }

    /// Whether the time is left out that comes after `before` others.
    fn is_skipped(&self, planned: Timestamp, before: u32) -> bool {
        before < self.marks.skip_next
            || self.marks.skip_until.is_some_and(|until| planned < until)
            || self.marks.skip_at.contains(&planned)
    }

    /// It is due so often that nobody wants to be told.
    fn is_frequent(&self, planned: Timestamp, zone: &TimeZone) -> bool {
        let then = self.schedule.after(planned, zone).next();
        then.is_some_and(|then| then.duration_since(planned) < TOO_OFTEN)
    }

    fn due(&self, task: &TaskId, next: Next, skipped: bool) -> Due {
        Due {
            task: task.clone(),
            title: self.title.clone(),
            at: next.at,
            skipped,
            moved_from: next.postponed.then_some(next.planned),
        }
    }

    /// Everything until then has been dealt with.
    fn done(&mut self, until: Timestamp) {
        self.marks.done_until = self.marks.done_until.max(until);
        self.marks.postponed = None;
        self.marks.skip_at = self.marks.skip_at.split_off(&self.marks.done_until);
        self.marks.skip_at.remove(&self.marks.done_until);
        self.told = None;
    }

    /// Finds a time by when it is due.
    fn find(&self, at: Timestamp, zone: &TimeZone) -> Option<Next> {
        self.times(zone).map(|(next, _)| next).take_while(|next| next.at <= at).find(|next| next.at == at)
    }

    /// Goes past everything that is due by now, and says what is left to do.
    fn catch_up(
        &mut self,
        task: &TaskId,
        now: Timestamp,
        zone: &TimeZone,
        late: SignedDuration,
    ) -> Option<Event> {
        let mut latest = None;
        while let Some(next) = self.next(zone).filter(|next| next.at <= now) {
            let skipped = self.is_skipped(next.planned, 0);
            if self.marks.skip_next > 0 {
                self.marks.skip_next -= 1;
            }
            if !skipped {
                latest = Some(self.due(task, next, false));
            }
            self.done(next.planned);
        }
        if self.marks.skip_until.is_some_and(|until| until <= now) {
            self.marks.skip_until = None;
        }
        // Three days of sleep are one run, not three.
        let due = latest?;
        let behind = now.duration_since(due.at);
        Some(if behind > late.max(ON_TIME) {
            Event::Missed(due)
        } else {
            Event::Start { due, late: behind > ON_TIME }
        })
    }
}

impl Agenda {
    /// Puts a task on the agenda or changes it. Marks that belong to another schedule are void.
    pub fn put(&mut self, task: TaskId, title: String, schedule: Schedule, marks: Marks) {
        let told = self
            .entries
            .get(&task)
            .filter(|entry| entry.marks.said == marks.said)
            .and_then(|entry| entry.told);
        self.entries.insert(task, Entry { title, schedule, marks, told });
    }

    /// Takes a task off.
    pub fn remove(&mut self, task: &TaskId) {
        self.entries.remove(task);
    }

    /// What has to be remembered about a task.
    pub fn marks(&self, task: &TaskId) -> Option<&Marks> {
        self.entries.get(task).map(|entry| &entry.marks)
    }

    /// Nothing starts by itself, until then or until somebody says so.
    pub const fn pause(&mut self, pause: Pause) {
        self.paused = Some(pause);
    }

    /// Everything starts by itself again. What was due before `now` is not made up for. Returns the tasks whose marks
    /// have changed.
    pub fn resume(&mut self, now: Timestamp) -> Vec<TaskId> {
        if self.paused.take().is_none() {
            return Vec::new();
        }
        // What is due at this very moment is not over yet.
        let over = now.checked_sub(SignedDuration::from_millis(1)).unwrap_or(now);
        for entry in self.entries.values_mut() {
            entry.done(over);
        }
        self.entries.keys().cloned().collect()
    }

    /// Whether nothing starts by itself.
    pub const fn paused(&self) -> Option<Pause> {
        self.paused
    }

    /// When the pause has ended, if its time is over and nobody has said that it is.
    pub fn pause_is_over(&self, now: Timestamp) -> Option<Timestamp> {
        self.paused?.until.filter(|&until| until <= now)
    }

    fn is_paused_at(&self, at: Timestamp) -> bool {
        self.paused.is_some_and(|pause| pause.covers(at))
    }

    /// What has come up by now. Whatever it returns counts as dealt with, so the [marks](Self::marks) of these tasks
    /// have to be written down before anything is begun.
    pub fn poll(&mut self, now: Timestamp, zone: &TimeZone, rules: Rules) -> Vec<Event> {
        let mut events = Vec::new();
        if self.is_paused_at(now) {
            return events;
        }
        for (task, entry) in &mut self.entries {
            if entry.marks.done_until.duration_since(now) > IMPOSSIBLE {
                entry.marks.done_until = now;
            }
            events.extend(entry.catch_up(task, now, zone, rules.late));
            let Some(next) = entry.next(zone) else { continue };
            if entry.wants_notice(next, zone, rules) && next.at.duration_since(now) <= rules.notice {
                entry.told = Some(next.at);
                events.push(Event::Soon(entry.due(task, next, false)));
            }
        }
        events
    }

    /// When to ask again, at the latest.
    pub fn next_poll(&self, zone: &TimeZone, rules: Rules) -> Option<Timestamp> {
        if let Some(pause) = self.paused {
            return pause.until;
        }
        let times = self.entries.values().filter_map(|entry| {
            let next = entry.next(zone)?;
            let notice =
                entry.wants_notice(next, zone, rules).then(|| next.at.checked_sub(rules.notice).ok());
            Some(notice.flatten().unwrap_or(next.at))
        });
        times.min()
    }

    /// What is due until then, in order, at most so many.
    pub fn upcoming(&self, until: Timestamp, zone: &TimeZone, limit: usize) -> Vec<Due> {
        let mut all = Vec::new();
        for (task, entry) in &self.entries {
            let times = entry.times(zone).take_while(|(next, _)| next.at <= until);
            for (next, skipped) in times.take(limit) {
                all.push(entry.due(task, next, self.is_paused_at(next.at) || skipped));
            }
        }
        all.sort_by(|one, other| (one.at, &one.task).cmp(&(other.at, &other.task)));
        all.truncate(limit);
        all
    }

    /// When a task will really start, with everything that was left out or put off. `None` if it is not on the agenda.
    pub fn times(&self, task: &TaskId, zone: &TimeZone, limit: usize) -> Option<Vec<Timestamp>> {
        let times = self.entries.get(task)?.times(zone).filter(|(_, skipped)| !skipped);
        Some(times.map(|(next, _)| next.at).take(limit).collect())
    }

    /// Leaves a task out.
    pub fn skip(
        &mut self,
        task: &TaskId,
        how: Skip,
        now: Timestamp,
        zone: &TimeZone,
    ) -> Result<(), NoSuchTime> {
        let entry = self.entries.get_mut(task).ok_or(NoSuchTime::NoSchedule)?;
        match how {
            Skip::Today => {
                let tomorrow = zone.to_datetime(now).date().saturating_add(jiff::ToSpan::day(1));
                let midnight =
                    zone.to_ambiguous_timestamp(tomorrow.to_datetime(jiff::civil::Time::midnight()));
                let midnight = midnight.compatible().map_err(|_| NoSuchTime::NotDue)?;
                // Whoever says "today" of something that is due tomorrow has to hear that nothing was left out.
                entry.next(zone).filter(|next| next.at < midnight).ok_or(NoSuchTime::NotDue)?;
                entry.marks.skip_until = Some(midnight);
            }
            Skip::Next(times) => entry.marks.skip_next = times,
            Skip::At(at) => {
                let next = entry.find(at, zone).ok_or(NoSuchTime::NotDue)?;
                entry.marks.skip_at.insert(next.planned);
                if !next.postponed {
                    return Ok(());
                }
            }
        }
        if let Some(postponed) = entry.marks.postponed.take() {
            // Its own time has passed already, so skipping it means to be done with it.
            if postponed.from <= now {
                entry.done(postponed.from);
                entry.marks.skip_next = entry.marks.skip_next.saturating_sub(1);
            }
        }
        Ok(())
    }

    /// Takes back what was said with [`Agenda::skip`] and [`Agenda::later`], for one time or for all.
    pub fn unskip(
        &mut self,
        task: &TaskId,
        at: Option<Timestamp>,
        zone: &TimeZone,
    ) -> Result<(), NoSuchTime> {
        let is_paused = at.is_some_and(|at| self.is_paused_at(at));
        let entry = self.entries.get_mut(task).ok_or(NoSuchTime::NoSchedule)?;
        let Some(at) = at else {
            entry.marks.skip_until = None;
            entry.marks.skip_next = 0;
            entry.marks.skip_at.clear();
            if entry.marks.postponed.take().is_some() {
                entry.told = None;
            }
            return Ok(());
        };
        let wanted = entry.find(at, zone).ok_or(NoSuchTime::NotDue)?;
        if is_paused {
            return Err(NoSuchTime::Paused);
        }
        if wanted.postponed {
            entry.marks.postponed = None;
            entry.told = None;
        }
        // "The next three times" without this one are the two others.
        let last = entry.marks.skip_at.last().copied().max(entry.marks.skip_until);
        let mut left_out = std::collections::BTreeSet::new();
        for (count, (next, skipped)) in (0_u32..).zip(entry.times(zone)) {
            let may_come = count < entry.marks.skip_next || last.is_some_and(|last| next.planned <= last);
            if !may_come || left_out.len() >= MOST_SKIPPED {
                break;
            }
            if skipped && next.planned != wanted.planned {
                left_out.insert(next.planned);
            }
        }
        entry.marks.skip_until = None;
        entry.marks.skip_next = 0;
        entry.marks.skip_at = left_out;
        Ok(())
    }

    /// Puts off the next time that a task is due. Returns when it is due now.
    pub fn later(
        &mut self,
        task: &TaskId,
        by: SignedDuration,
        now: Timestamp,
        zone: &TimeZone,
    ) -> Option<Timestamp> {
        let entry = self.entries.get_mut(task)?;
        let next = entry.next(zone)?;
        // From now on if it is about to begin, otherwise from the time for which it was planned.
        let to = next.at.max(now).checked_add(by).ok()?;
        entry.marks.postponed = Some(Postponed { from: next.planned, to });
        entry.marks.skip_at.remove(&next.planned);
        entry.marks.skip_until = None;
        entry.marks.skip_next = 0;
        entry.told = None;
        Some(to)
    }

    /// The owner has started a task by hand. If it was about to begin anyway, that was it.
    pub fn started_by_hand(&mut self, task: &TaskId, zone: &TimeZone) -> bool {
        let Some(entry) = self.entries.get_mut(task) else { return false };
        let Some(next) = entry.next(zone).filter(|next| entry.told == Some(next.at)) else { return false };
        entry.done(next.planned);
        true
    }

    /// Whether the owner should hear of nothing more about this time: it was skipped, put off or begun.
    pub fn is_still_due(&self, due: &Due, zone: &TimeZone) -> bool {
        self.entries.get(&due.task).is_some_and(|entry| {
            entry.next(zone).is_some_and(|next| next.at == due.at && !entry.is_skipped(next.planned, 0))
        }) && !self.is_paused_at(due.at)
    }
}

impl Entry {
    fn wants_notice(&self, next: Next, zone: &TimeZone, rules: Rules) -> bool {
        rules.notice > SignedDuration::ZERO
            && self.told != Some(next.at)
            && !self.is_skipped(next.planned, 0)
            && (next.postponed || !self.is_frequent(next.planned, zone))
    }
}

#[cfg(test)]
mod tests;
