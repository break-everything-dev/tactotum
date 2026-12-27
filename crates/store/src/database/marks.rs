//! What the clock has to know after a restart.

use std::collections::{BTreeMap, BTreeSet};

use jiff::Timestamp;
use rusqlite::{OptionalExtension as _, params};
use tactotum_core::task::TaskId;

use super::{Database, millis, timestamp};
use crate::StoreError;

const PAUSED: &str = "paused";

/// What the clock knows about a task beyond its schedule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marks {
    /// The schedule as it was written when these marks were made. Another one makes them void.
    pub said: String,
    /// When it was read for the first time. "Tomorrow" is counted from here.
    pub read_at: Timestamp,
    /// Whatever was due until then has been dealt with.
    pub done_until: Timestamp,
    /// Everything is left out until then.
    pub skip_until: Option<Timestamp>,
    /// So many times are left out.
    pub skip_next: u32,
    /// Exactly these times are left out.
    pub skip_at: BTreeSet<Timestamp>,
    /// The next time was put off.
    pub postponed: Option<Postponed>,
}

/// A time that was put off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Postponed {
    /// When it was due.
    pub from: Timestamp,
    /// When it is due now.
    pub to: Timestamp,
}

impl Marks {
    /// Those of a schedule that is new.
    pub fn new(said: &str, now: Timestamp) -> Self {
        let said = said.to_owned();
        Self {
            said,
            read_at: now,
            done_until: now,
            skip_until: None,
            skip_next: 0,
            skip_at: BTreeSet::new(),
            postponed: None,
        }
    }
}

impl Database {
    /// The marks of all tasks.
    pub fn marks(&self) -> Result<BTreeMap<TaskId, Marks>, StoreError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(
            "SELECT task, said, read_at, done_until, skip_until, skip_next, postponed_from, postponed_to, skip_at
             FROM marks",
        )?;
        let rows = query.query_map([], |row| {
            let time = |index| row.get::<_, Option<i64>>(index).map(|millis| millis.map(timestamp));
            let marks = Marks {
                said: row.get(1)?,
                read_at: timestamp(row.get(2)?),
                done_until: timestamp(row.get(3)?),
                skip_until: time(4)?,
                skip_next: row.get(5)?,
                skip_at: times(&row.get::<_, String>(8)?),
                postponed: time(6)?.zip(time(7)?).map(|(from, to)| Postponed { from, to }),
            };
            Ok((TaskId(row.get(0)?), marks))
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Remembers the marks of a task, or forgets them.
    pub fn put_marks(&self, task: &TaskId, marks: Option<&Marks>) -> Result<(), StoreError> {
        let connection = self.lock();
        let Some(marks) = marks else {
            connection.execute("DELETE FROM marks WHERE task = ?1", [&task.0])?;
            return Ok(());
        };
        connection.execute(
            "INSERT OR REPLACE INTO marks
             (task, said, read_at, done_until, skip_until, skip_next, postponed_from, postponed_to, skip_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                task.0,
                marks.said,
                millis(marks.read_at),
                millis(marks.done_until),
                marks.skip_until.map(millis),
                marks.skip_next,
                marks.postponed.map(|postponed| millis(postponed.from)),
                marks.postponed.map(|postponed| millis(postponed.to)),
                serde_json::to_string(&marks.skip_at.iter().copied().map(millis).collect::<Vec<_>>())?,
            ],
        )?;
        Ok(())
    }

    /// Whether nothing starts by itself, and until when, if somebody has said that.
    pub fn paused(&self) -> Result<Option<Option<Timestamp>>, StoreError> {
        let sql = "SELECT until FROM switches WHERE name = ?1";
        let until = self.lock().query_row(sql, [PAUSED], |row| row.get::<_, Option<i64>>(0)).optional()?;
        Ok(until.map(|until| until.map(timestamp)))
    }

    /// Remembers whether anything starts by itself: `None` if it does.
    pub fn pause(&self, paused: Option<Option<Timestamp>>) -> Result<(), StoreError> {
        let connection = self.lock();
        match paused {
            Some(until) => connection.execute(
                "INSERT OR REPLACE INTO switches (name, until) VALUES (?1, ?2)",
                params![PAUSED, until.map(millis)],
            )?,
            None => connection.execute("DELETE FROM switches WHERE name = ?1", [PAUSED])?,
        };
        Ok(())
    }
}

/// Whatever cannot be read is no time.
fn times(text: &str) -> BTreeSet<Timestamp> {
    let millis: Vec<i64> = serde_json::from_str(text).unwrap_or_default();
    millis.into_iter().map(timestamp).collect()
}

#[cfg(test)]
mod tests {
    use jiff::ToSpan as _;

    use super::*;

    #[test]
    fn marks_come_back_as_they_were() {
        let database = Database::in_memory().unwrap();
        let now: Timestamp = "2026-12-27T19:30:00Z".parse().unwrap();
        let task = TaskId("lights".into());
        let marks = Marks {
            skip_until: Some(now + 5.hours()),
            skip_next: 3,
            skip_at: [now + 24.hours(), now].into(),
            postponed: Some(Postponed { from: now, to: now + 15.minutes() }),
            ..Marks::new("daily at 9", now)
        };
        database.put_marks(&task, Some(&marks)).unwrap();
        assert_eq!(database.marks().unwrap(), BTreeMap::from([(task.clone(), marks)]));
        database.put_marks(&task, None).unwrap();
        assert_eq!(database.marks().unwrap(), BTreeMap::new());
    }

    #[test]
    fn a_pause_lasts_until_it_is_ended() {
        let database = Database::in_memory().unwrap();
        let until: Timestamp = "2027-01-05T07:00:00Z".parse().unwrap();
        for paused in [None, Some(None), Some(Some(until)), Some(None), None] {
            database.pause(paused).unwrap();
            assert_eq!(database.paused().unwrap(), paused);
        }
    }
}
