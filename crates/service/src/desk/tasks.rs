//! The folder with the tasks, and what is in it.

use std::sync::Arc;

use jiff::{Timestamp, ToSpan as _};
use tactotum_core::schedule::{self, Misunderstood, Understood};
use tactotum_core::task::{Memory, Task, TaskId};
use tactotum_protocol::{Failure, News, Reading, Skip, TaskCard, Wish};
use tactotum_store::Marks;

use super::{Desk, KnownTask};
use crate::agenda::{NoSuchTime, Pause};
use crate::store::{failure, told};
use crate::words;

/// So many of the next times are shown with a schedule.
const NEXT_TIMES: usize = 5;

impl Desk {
    /// Reads the folder again. Whoever has changed a file with an editor finds it in force at once.
    pub fn read_tasks(&self) -> Result<(), Failure> {
        let files = self.store.tasks.list().map_err(told)?;
        let mut known = self.store.database.marks().map_err(told)?;
        let (now, zone) = (self.now(), self.world.clock.zone());
        let mut new_marks = Vec::new();
        let mut state = self.state();
        let mut before = std::mem::take(&mut state.tasks);
        let mut changed = false;
        for file in files {
            let (id, when) = (file.task.id.clone(), file.task.when.trim().to_owned());
            // The agenda knows best; the database only knows what it was told last.
            let marks = state
                .agenda
                .marks(&id)
                .cloned()
                .or_else(|| known.remove(&id))
                .filter(|marks| marks.said == when);
            known.remove(&id);
            let marks = marks.unwrap_or_else(|| {
                // Written while nobody was watching: "tomorrow" is the day after it was written.
                let read_at = file.changed.filter(|&changed| changed <= now).unwrap_or(now);
                let marks = Marks { read_at, ..Marks::new(&when, now) };
                new_marks.push((id.clone(), Some(marks.clone())));
                marks
            });
            let reading = (!when.is_empty()).then(|| schedule::read(&when, zone.to_datetime(marks.read_at)));
            match &reading {
                Some(Ok(understood)) if file.task.enabled => {
                    // Whoever switches a task on again does not want what was due while it was off.
                    let was_off = before.get(&id).is_some_and(|known| !known.file.task.enabled);
                    let marks = if was_off { Marks { done_until: now, ..marks } } else { marks };
                    state.agenda.put(id.clone(), file.task.title.clone(), understood.schedule.clone(), marks);
                }
                _ => state.agenda.remove(&id),
            }
            changed |= before.remove(&id).is_none_or(|old| old.file != file);
            state.tasks.insert(id, KnownTask { file, reading });
        }
        for id in before.keys() {
            state.agenda.remove(id);
        }
        changed |= !before.is_empty();
        drop(state);
        // Files that are gone, also while the service was not running.
        new_marks.extend(known.into_keys().chain(before.into_keys()).map(|id| (id, None)));
        for (id, marks) in new_marks {
            self.store.database.put_marks(&id, marks.as_ref()).map_err(told)?;
        }
        if changed {
            self.tell(News::Tasks);
            self.agenda_has_changed(&[])?;
        }
        Ok(())
    }

    /// A task, or a sentence that says that there is none.
    pub fn task(&self, id: &TaskId) -> Result<KnownTask, Failure> {
        self.state().tasks.get(id).cloned().ok_or_else(|| no_such_task(id))
    }

    /// Everything about a task.
    pub fn task_card(&self, known: &KnownTask) -> Result<TaskCard, Failure> {
        let task = known.file.task.clone();
        let (last, usual_seconds) = self.store.database.last_run(&task.id).map_err(told)?;
        let route = self.store.database.route(&task.id).map_err(told)?;
        let route = route.filter(|route| route.instructions.trim() == task.instructions.trim());
        let mut reading = known.reading.as_ref().map(|reading| self.reading(reading)).unwrap_or_default();
        let zone = self.world.clock.zone();
        if let Some(times) = self.state().agenda.times(&task.id, &zone, NEXT_TIMES) {
            reading.next = times;
        }
        Ok(TaskCard {
            reading,
            route: route.as_ref().map(words::route).unwrap_or_default(),
            last,
            usual_seconds,
            problem: known.file.problem.clone(),
            task,
        })
    }

    pub fn reading(&self, reading: &Result<Understood, Misunderstood>) -> Reading {
        match reading {
            Ok(Understood { schedule, notes }) => {
                let times = schedule.after(self.now(), &self.world.clock.zone());
                Reading {
                    plain: schedule.to_string(),
                    next: times.take(NEXT_TIMES).collect(),
                    notes: notes.clone(),
                    problem: None,
                }
            }
            Err(wrong) => {
                Reading { problem: Some(format!("{} {}", wrong.what, wrong.hint)), ..Reading::default() }
            }
        }
    }

    /// Takes the time out of a sentence that says what and when, if it is clear that there is one.
    pub fn read_wish(&self, text: &str) -> Wish {
        let now = self.world.clock.zone().to_datetime(self.now());
        schedule::take_out(text, now).map_or_else(
            || Wish { instructions: text.to_owned(), ..Wish::default() },
            |wish| Wish {
                instructions: wish.what,
                when: wish.when,
                reading: self.reading(&Ok(wish.understood)),
            },
        )
    }

    /// Keeps a task.
    pub fn save_task(self: &Arc<Self>, mut task: Task) -> Result<TaskCard, Failure> {
        if task.instructions.trim().is_empty() {
            return Err(failure("the task does not say what to do", "Write it down in plain English."));
        }
        if let Memory::Shared(name) = &task.memory
            && ["off", "own", "yes", "no", "none", "on"].contains(&name.to_lowercase().as_str())
        {
            return Err(failure("a notebook cannot have this name", "Choose another one."));
        }
        // What was shown comes with its route, and gets its own name now.
        let shown = self.lessons.take(&task.id);
        if shown.is_some() {
            task.id = TaskId::default();
        }
        if !task.when.trim().is_empty() {
            task.when = self.when_to_keep(&task)?;
        }
        let id = self.store.tasks.save(&task).map_err(told)?;
        if let Some(mut route) = shown {
            // It was found for these words, even if the owner has polished them.
            task.instructions.trim().clone_into(&mut route.instructions);
            self.store.database.put_route(&id, Some(&route)).map_err(told)?;
        }
        self.read_tasks()?;
        self.task_card(&self.task(&id)?)
    }

    /// The schedule of a task as it is written down. What counts from today, such as "in 3 minutes" or "every other
    /// Tuesday", would mean something else tomorrow. So that is kept in a sentence of ours, which always means the same.
    fn when_to_keep(&self, task: &Task) -> Result<String, Failure> {
        let when = task.when.trim();
        let now = self.world.clock.zone().to_datetime(self.now());
        // It may have been written by hand some days ago, and then it counts from there.
        let known = self.task(&task.id).ok().filter(|known| known.file.task.when.trim() == when);
        let is_known = known.is_some();
        let understood = match known.and_then(|known| known.reading) {
            Some(Ok(understood)) => understood,
            _ => schedule::read(when, now)
                .map_err(|wrong| Failure { what: wrong.what, hint: Some(wrong.hint) })?,
        };
        let another_day = now.saturating_add(8.days().hours(1).minutes(7));
        let means_the_same = |text: &str, now| {
            schedule::read(text, now).is_ok_and(|other| other.schedule == understood.schedule)
        };
        let ours = understood.schedule.to_string();
        if means_the_same(when, another_day) || !means_the_same(&ours, another_day) {
            return Ok(when.to_owned());
        }
        if is_known {
            // What was left out or put off stays so.
            let mut state = self.state();
            if let Some(marks) = state.agenda.marks(&task.id).cloned() {
                let marks = Marks { said: ours.clone(), ..marks };
                self.store.database.put_marks(&task.id, Some(&marks)).map_err(told)?;
                state.agenda.put(task.id.clone(), task.title.clone(), understood.schedule.clone(), marks);
            }
        }
        Ok(ours)
    }

    /// Deletes a task with everything that belongs to it alone. Its runs stay until their time has come.
    pub fn delete_task(&self, id: &TaskId) -> Result<(), Failure> {
        let known = self.task(id)?;
        self.store.tasks.delete(id).map_err(told)?;
        self.store.database.put_route(id, None).map_err(told)?;
        if let Some(name) = super::notebook_of(&known.file.task) {
            let shared = self.state().tasks.values().any(|other| {
                other.file.task.id != *id && super::notebook_of(&other.file.task).as_ref() == Some(&name)
            });
            if !shared {
                self.delete_notebook(&name)?;
            }
        }
        self.read_tasks()
    }

    pub fn skip(&self, id: &TaskId, how: Skip) -> Result<(), Failure> {
        let (now, zone) = (self.now(), self.world.clock.zone());
        let skipped = self.state().agenda.skip(id, how, now, &zone);
        skipped.map_err(|why| self.no_such_time(id, why, matches!(how, Skip::Today)))?;
        self.agenda_has_changed(std::slice::from_ref(id))
    }

    pub fn unskip(&self, id: &TaskId, at: Option<Timestamp>) -> Result<(), Failure> {
        let zone = self.world.clock.zone();
        let put_back = self.state().agenda.unskip(id, at, &zone);
        put_back.map_err(|why| self.no_such_time(id, why, false))?;
        self.agenda_has_changed(std::slice::from_ref(id))
    }

    /// Puts off the next time. Returns when it is due now.
    pub fn later(&self, id: &TaskId, minutes: Option<u32>) -> Result<Timestamp, Failure> {
        let (now, zone) = (self.now(), self.world.clock.zone());
        let then = {
            let mut state = self.state();
            let minutes = minutes.unwrap_or(state.settings.later_minutes).clamp(1, 7 * 24 * 60);
            let by = jiff::SignedDuration::from_mins(i64::from(minutes));
            state.agenda.later(id, by, now, &zone)
        };
        let then = then.ok_or_else(|| self.not_on_the_agenda(id))?;
        self.agenda_has_changed(std::slice::from_ref(id))?;
        Ok(then)
    }

    /// Starts nothing by itself, until somebody says so or until a time, or does so again.
    pub fn pause(&self, paused: bool, until: Option<Timestamp>) -> Result<(), Failure> {
        let now = self.now();
        if !paused {
            return self.resume(now);
        }
        if until.is_some_and(|until| until <= now) {
            return Err(failure("this time is over already", "Say when everything should go on."));
        }
        self.store.database.pause(Some(until)).map_err(told)?;
        self.state().agenda.pause(Pause { until });
        self.tell(News::Paused { paused, until });
        self.agenda_has_changed(&[])
    }

    /// Everything starts by itself again. What was due before this time is not made up for.
    fn resume(&self, from: Timestamp) -> Result<(), Failure> {
        let changed = self.state().agenda.resume(from);
        // First the marks: if this is interrupted, it is still paused, and nothing runs that should not.
        self.agenda_has_changed(&changed)?;
        self.store.database.pause(None).map_err(told)?;
        self.tell(News::Paused { paused: false, until: None });
        Ok(())
    }

    /// Ends a pause whose time is over.
    pub fn end_pause_in_time(&self) -> Result<(), Failure> {
        let over = self.state().agenda.pause_is_over(self.now());
        over.map_or(Ok(()), |until| self.resume(until))
    }

    fn no_such_time(&self, id: &TaskId, why: NoSuchTime, today: bool) -> Failure {
        let title = self.task(id).map(|known| known.file.task.title).unwrap_or_default();
        match why {
            NoSuchTime::NoSchedule => self.not_on_the_agenda(id),
            NoSuchTime::NotDue if today => {
                failure(format!("“{title}” is not due any more today, so nothing was left out"), None)
            }
            NoSuchTime::NotDue => failure(
                format!("“{title}” is not due at that time"),
                "Look again: its times may have changed.",
            ),
            NoSuchTime::Paused => {
                failure("everything is paused then, so nothing starts by itself", "End the pause first.")
            }
        }
    }

    fn not_on_the_agenda(&self, id: &TaskId) -> Failure {
        match self.task(id) {
            Err(failure) => failure,
            Ok(known) => failure(
                format!("“{}” has no schedule in force", known.file.task.title),
                "Give it one, or switch it on.",
            ),
        }
    }
}

pub fn no_such_task(id: &TaskId) -> Failure {
    let name = tactotum_core::text::plain(&id.0, 60);
    failure(format!("there is no task called “{name}”"), "“tactotum list” shows all of them.")
}
