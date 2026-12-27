//! Runs and their steps.

use jiff::civil::DateTime;
use jiff::{Timestamp, ToSpan as _};
use rusqlite::{OptionalExtension as _, Row, named_params, params};
use serde::Serialize;
use serde::de::DeserializeOwned;
use tactotum_core::phone::PhoneId;
use tactotum_core::route::Route;
use tactotum_core::run::{Effort, Outcome, Run, RunId, Step};
use tactotum_core::task::TaskId;

use super::{Database, millis, timestamp};
use crate::StoreError;

/// A run and whether it is kept for good.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    /// The run.
    pub run: Run,
    /// It is not thrown away when its time has come.
    pub kept: bool,
}

const COLUMNS: &str =
    "id, task, title, instructions, phone, started, ended, outcome, effort, film, models, kept";
/// Names of runs are their beginnings, so that they sort by themselves.
const NAME: &str = "%Y%m%d-%H%M%S-%3f";

impl Database {
    /// A name for a run that begins now. Later runs have larger names, even if the clock was set back.
    pub fn new_run_id(&self, now: Timestamp) -> Result<RunId, StoreError> {
        let last: Option<String> = self.lock().query_row("SELECT max(id) FROM runs", [], |row| row.get(0))?;
        let name = |at: DateTime| at.strftime(NAME).to_string();
        let now = jiff::tz::TimeZone::UTC.to_datetime(now);
        let after_last = last
            .as_ref()
            .filter(|last| name(now) <= **last)
            .and_then(|last| DateTime::strptime("%Y%m%d-%H%M%S-%f", last).ok())
            .map(|last| last.saturating_add(1.millisecond()));
        Ok(RunId(name(after_last.unwrap_or(now))))
    }

    /// Writes down how a run stands. What is there is replaced.
    pub fn put_run(&self, run: &Run) -> Result<(), StoreError> {
        self.lock().execute(
            "INSERT INTO runs (id, task, title, instructions, phone, started, ended, outcome, effort, film, models)
             VALUES (:id, :task, :title, :instructions, :phone, :started, :ended, :outcome, :effort, :film, :models)
             ON CONFLICT (id) DO UPDATE SET phone = :phone, ended = :ended, outcome = :outcome, effort = :effort,
                                            film = :film, models = :models",
            named_params! {
                ":id": run.id.0,
                ":task": run.task.as_ref().map(|task| &task.0),
                ":title": run.title,
                ":instructions": run.instructions,
                ":phone": run.phone.0,
                ":started": millis(run.started),
                ":ended": run.ended.map(millis),
                ":outcome": run.outcome.as_ref().map(json).transpose()?,
                ":effort": json(&run.effort)?,
                ":film": run.film,
                ":models": json(&run.models)?,
            },
        )?;
        Ok(())
    }

    /// Adds a step to a run.
    pub fn put_step(&self, run: &RunId, step: &Step) -> Result<(), StoreError> {
        let text = json(step)?;
        self.lock().execute(
            "INSERT OR REPLACE INTO steps (run, number, step) VALUES (?1, ?2, ?3)",
            params![run.0, step.number, text],
        )?;
        Ok(())
    }

    /// One run.
    pub fn run(&self, id: &RunId) -> Result<Option<Kept>, StoreError> {
        let sql = format!("SELECT {COLUMNS} FROM runs WHERE id = ?1");
        self.lock().query_row(&sql, [&id.0], |row| Ok(read_run(row))).optional()?.transpose()
    }

    /// Its steps.
    pub fn steps(&self, run: &RunId) -> Result<Vec<Step>, StoreError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached("SELECT step FROM steps WHERE run = ?1 ORDER BY number")?;
        let steps = query.query_map([&run.0], |row| row.get::<_, String>(0))?;
        steps.map(|step| Ok(serde_json::from_str(&step?)?)).collect()
    }

    /// Runs, the newest first.
    pub fn runs(
        &self,
        task: Option<&TaskId>,
        limit: u32,
        before: Option<&RunId>,
    ) -> Result<Vec<Kept>, StoreError> {
        let sql = format!(
            "SELECT {COLUMNS} FROM runs WHERE (?1 IS NULL OR task = ?1) AND (?2 IS NULL OR id < ?2)
             ORDER BY id DESC LIMIT ?3"
        );
        self.query_runs(&sql, params![task.map(|task| &task.0), before.map(|run| &run.0), limit])
    }

    /// How the last run of a task ended, and how long its successful runs usually take, in seconds.
    pub fn last_run(&self, task: &TaskId) -> Result<(Option<Run>, Option<u32>), StoreError> {
        let runs = self.runs(Some(task), 12, None)?;
        let mut seconds: Vec<u32> = runs
            .iter()
            .filter(|kept| matches!(kept.run.outcome, Some(Outcome::Done(_))))
            .filter_map(|kept| u32::try_from(kept.run.ended?.duration_since(kept.run.started).as_secs()).ok())
            .collect();
        seconds.sort_unstable();
        let usual = seconds.get(seconds.len() / 2).copied();
        Ok((runs.into_iter().map(|kept| kept.run).find(|run| run.ended.is_some()), usual))
    }

    /// Runs that never ended, because the service was interrupted.
    pub fn unfinished_runs(&self) -> Result<Vec<Kept>, StoreError> {
        self.query_runs(&format!("SELECT {COLUMNS} FROM runs WHERE ended IS NULL ORDER BY id"), [])
    }

    /// Runs that ended before this time and are not kept.
    pub fn old_runs(&self, before: Timestamp) -> Result<Vec<RunId>, StoreError> {
        let connection = self.lock();
        let mut query =
            connection.prepare_cached("SELECT id FROM runs WHERE NOT kept AND ended < ?1 ORDER BY id")?;
        let ids = query.query_map([millis(before)], |row| row.get(0).map(RunId))?;
        Ok(ids.collect::<Result<_, _>>()?)
    }

    /// Runs that want attention and have not been seen, the newest first.
    pub fn unseen_runs(&self) -> Result<Vec<Run>, StoreError> {
        let sql = format!("SELECT {COLUMNS} FROM runs WHERE NOT seen AND ended IS NOT NULL ORDER BY id DESC");
        let runs = self.query_runs(&sql, [])?.into_iter().map(|kept| kept.run);
        Ok(runs.filter(|run| run.outcome.as_ref().is_some_and(Outcome::wants_attention)).collect())
    }

    /// The owner knows how this run has ended, or all of them. Returns whether that is new for any.
    pub fn see_run(&self, id: Option<&RunId>) -> Result<bool, StoreError> {
        let sql = "UPDATE runs SET seen = 1 WHERE NOT seen AND ended IS NOT NULL AND (?1 IS NULL OR id = ?1)";
        Ok(self.lock().execute(sql, [id.map(|id| &id.0)])? > 0)
    }

    /// Keeps a run for good, or no longer. Returns whether there is such a run.
    pub fn keep_run(&self, id: &RunId, keep: bool) -> Result<bool, StoreError> {
        Ok(self.lock().execute("UPDATE runs SET kept = ?2 WHERE id = ?1", params![id.0, keep])? > 0)
    }

    /// The film of a run is gone.
    pub fn forget_film(&self, id: &RunId) -> Result<(), StoreError> {
        self.lock().execute("UPDATE runs SET film = 0 WHERE id = ?1", [&id.0])?;
        Ok(())
    }

    /// Forgets a run and its steps.
    pub fn delete_run(&self, id: &RunId) -> Result<(), StoreError> {
        self.lock().execute("DELETE FROM runs WHERE id = ?1", [&id.0])?;
        Ok(())
    }

    /// How a task was done before. A route that cannot be read any more is none.
    pub fn route(&self, task: &TaskId) -> Result<Option<Route>, StoreError> {
        let connection = self.lock();
        let text: Option<String> = connection
            .query_row("SELECT route FROM routes WHERE task = ?1", [&task.0], |row| row.get(0))
            .optional()?;
        let route: Option<Route> = text.and_then(|text| serde_json::from_str(&text).ok());
        Ok(route.filter(|route| route.version == tactotum_core::route::VERSION))
    }

    /// Remembers how a task is done, or forgets it.
    pub fn put_route(&self, task: &TaskId, route: Option<&Route>) -> Result<(), StoreError> {
        let text = route.map(json).transpose()?;
        let connection = self.lock();
        match text {
            Some(text) => connection.execute(
                "INSERT OR REPLACE INTO routes (task, route) VALUES (?1, ?2)",
                params![task.0, text],
            )?,
            None => connection.execute("DELETE FROM routes WHERE task = ?1", [&task.0])?,
        };
        Ok(())
    }

    fn query_runs(&self, sql: &str, values: impl rusqlite::Params) -> Result<Vec<Kept>, StoreError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(sql)?;
        let rows = query.query_map(values, |row| Ok(read_run(row)))?;
        rows.map(|row| row?).collect()
    }
}

fn json(value: &impl Serialize) -> Result<String, StoreError> {
    Ok(serde_json::to_string(value)?)
}

fn parsed<T: DeserializeOwned>(text: &str) -> Result<T, StoreError> {
    Ok(serde_json::from_str(text)?)
}

fn read_run(row: &Row<'_>) -> Result<Kept, StoreError> {
    let outcome: Option<String> = row.get("outcome")?;
    let effort: Effort = parsed(&row.get::<_, String>("effort")?)?;
    let run = Run {
        id: RunId(row.get("id")?),
        task: row.get::<_, Option<String>>("task")?.map(TaskId),
        title: row.get("title")?,
        instructions: row.get("instructions")?,
        phone: PhoneId(row.get("phone")?),
        started: timestamp(row.get("started")?),
        ended: row.get::<_, Option<i64>>("ended")?.map(timestamp),
        outcome: outcome.as_deref().map(parsed).transpose()?,
        effort,
        film: row.get("film")?,
        models: parsed(&row.get::<_, String>("models")?)?,
    };
    Ok(Kept { run, kept: row.get("kept")? })
}

#[cfg(test)]
mod tests {
    use tactotum_core::run::Source;

    use super::*;

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    fn run(database: &Database, started: &str, task: Option<&str>) -> Run {
        let started = at(started);
        let run = Run {
            id: database.new_run_id(started).unwrap(),
            task: task.map(|task| TaskId(task.into())),
            title: "Lights".into(),
            instructions: "Open Lumen.".into(),
            phone: PhoneId("made-up".into()),
            started,
            ended: Some(started + 9.seconds()),
            outcome: Some(Outcome::Done("The lights are on.".into())),
            effort: Effort { questions: 2, ..Effort::default() },
            film: true,
            models: vec!["a script".into()],
        };
        database.put_run(&run).unwrap();
        run
    }

    #[test]
    fn a_run_comes_back_as_it_was() {
        let database = Database::in_memory().unwrap();
        let first = run(&database, "2026-12-27T19:30:00Z", Some("lights"));
        assert_eq!(database.run(&first.id).unwrap(), Some(Kept { run: first.clone(), kept: false }));
        assert_eq!(database.last_run(&TaskId("lights".into())).unwrap(), (Some(first), Some(9)));
    }

    #[test]
    fn later_runs_have_larger_names_even_if_the_clock_was_set_back() {
        let database = Database::in_memory().unwrap();
        let times =
            ["2026-12-27T19:30:00Z", "2026-12-27T19:30:00Z", "2026-12-27T18:30:00Z", "2026-12-28T00:00:00Z"];
        let names: Vec<RunId> = times.iter().map(|time| run(&database, time, None).id).collect();
        assert!(names.is_sorted_by(|one, next| one < next), "{names:?}");
        let page = |before| -> Vec<RunId> {
            database.runs(None, 2, before).unwrap().into_iter().map(|kept| kept.run.id).collect()
        };
        assert_eq!(page(None), [names[3].clone(), names[2].clone()]);
        assert_eq!(page(Some(&names[2])), [names[1].clone(), names[0].clone()]);
    }

    #[test]
    fn old_runs_go_unless_they_are_kept_and_take_their_steps_along() {
        let database = Database::in_memory().unwrap();
        let old = run(&database, "2026-12-01T10:00:00Z", None);
        let kept = run(&database, "2026-12-01T11:00:00Z", None);
        let new = run(&database, "2026-12-27T10:00:00Z", None);
        database.keep_run(&kept.id, true).unwrap();
        let step = Step {
            number: 1,
            at_millis: 0,
            what: "Tapped “Play”".into(),
            why: None,
            source: Source::Route,
            package: "com.example".into(),
            place: None,
            touched: None,
            screen: tactotum_core::screen::Size::default(),
            decided_millis: 0,
            acted_millis: 0,
            picture: false,
        };
        database.put_step(&old.id, &step).unwrap();
        assert_eq!(database.steps(&old.id).unwrap(), [step]);
        assert_eq!(database.old_runs(at("2026-12-24T00:00:00Z")).unwrap(), std::slice::from_ref(&old.id));
        database.delete_run(&old.id).unwrap();
        assert_eq!(database.steps(&old.id).unwrap(), []);
        assert_eq!(database.runs(None, 9, None).unwrap().len(), 2);
        assert!(database.run(&new.id).unwrap().is_some());
    }
}
