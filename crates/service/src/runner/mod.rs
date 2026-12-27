//! One run, from waking the phone to putting it back as it was.

mod company;
mod phone;

use std::sync::Arc;
use std::time::Duration;

use jiff::Timestamp;
use tactotum_core::memory::{JournalEntry, Notebook};
use tactotum_core::phone::{PhoneId, Presence};
use tactotum_core::run::{Effort, Outcome, Run, RunId};
use tactotum_core::task::{Task, WhenInUse};
use tactotum_pilot::{Job, Limits, Models, Report, RouteNews, Stop};
use tactotum_protocol::{Due, Failure, News};
use tokio::time::Instant;

use crate::desk::{Desk, Running, notebook_of};
use crate::notices;
use crate::store::{sentence, told};
use company::Companion;

/// The pilot watches the time itself. If it does not come back this long after it, something is wrong with it.
const GRACE: Duration = Duration::from_secs(30);

/// What is wanted.
#[derive(Debug, Clone)]
pub enum Wish {
    /// It was due.
    Due {
        /// Which task.
        task: Task,
        /// For when it was planned.
        due: Due,
    },
    /// The owner wants it now.
    ByHand(Task),
    /// The owner wants it now, and only once.
    Once(Task),
}

impl Wish {
    const fn task(&self) -> &Task {
        match self {
            Self::Due { task, .. } | Self::ByHand(task) | Self::Once(task) => task,
        }
    }

    /// Nobody is waiting for it, and somebody may be using the phone for something else.
    const fn is_due(&self) -> bool {
        matches!(self, Self::Due { .. })
    }
}

/// A run that is being done.
struct Runner {
    desk: Arc<Desk>,
    id: RunId,
    wish: Wish,
    stop: Stop,
    began: Timestamp,
}

/// What came of it.
struct Result {
    outcome: Outcome,
    report: Option<Report>,
}

impl From<Outcome> for Result {
    fn from(outcome: Outcome) -> Self {
        Self { outcome, report: None }
    }
}

/// For `?`: it cannot be done, for this reason.
fn failed(failure: &Failure) -> Outcome {
    let hint = failure.hint.as_deref().unwrap_or_default();
    Outcome::Failed(format!("{} {hint}", failure.what).trim_end().to_owned())
}

impl Desk {
    /// Begins a run and returns at once.
    pub fn begin(self: &Arc<Self>, wish: Wish) -> std::result::Result<RunId, Failure> {
        let began = self.now();
        let stop = Stop::default();
        let mut state = self.state();
        let id = self.store.database.new_run_id(began).map_err(told)?;
        let task = wish.task();
        let first_words = tactotum_core::text::plain(&task.instructions, 50);
        let run = Run {
            id: id.clone(),
            task: Some(task.id.clone()).filter(|id| !id.0.is_empty() && !matches!(wish, Wish::Once(_))),
            title: if matches!(wish, Wish::Once(_)) { first_words } else { task.title.clone() },
            instructions: task.instructions.clone(),
            phone: task.phone.clone().unwrap_or_else(|| PhoneId(String::new())),
            started: began,
            ended: None,
            outcome: None,
            effort: Effort::default(),
            film: false,
            models: Vec::new(),
        };
        self.store.database.put_run(&run).map_err(told)?;
        let running = Running { run: run.clone(), steps: Vec::new(), stop: stop.clone(), question: None };
        state.running.insert(id.clone(), running);
        drop(state);
        self.tell(News::Began(Box::new(run)));
        let runner = Runner { desk: self.clone(), id: id.clone(), wish, stop, began };
        tokio::spawn(runner.go());
        Ok(id)
    }
}

impl Runner {
    async fn go(self) {
        let result = self.work().await.unwrap_or_else(Result::from);
        if let Err(failure) = self.write_down(result).await {
            tracing::error!(%failure, "the run could not be written down");
            self.desk.tell(News::Problem(failure));
        }
    }

    fn busy(&self, what: &str) {
        self.desk.tell(News::Busy { run: self.id.clone(), what: what.to_owned() });
    }

    /// Changes what is known about the run.
    fn note(&self, change: impl FnOnce(&mut Running)) {
        if let Some(running) = self.desk.state().running.get_mut(&self.id) {
            change(running);
        }
    }

    async fn work(&self) -> std::result::Result<Result, Outcome> {
        let phone = self.find_phone().await?;
        self.note(|running| running.run.phone = phone.clone());
        let queue = self.desk.queue(&phone);
        let _turn = if let Ok(turn) = queue.try_lock() {
            turn
        } else {
            self.busy("Waiting for another task on this phone");
            self.unless_stopped(queue.lock()).await?
        };
        let _awake = self.desk.world.desktop.stay_awake("A task is running on the phone").await;
        let handset = self.connect(&phone).await?;
        let before = self.wait_until_free(&*handset).await?;
        // From here on the phone is ours, and has to be put back however this ends.
        let result = self.on_phone(&phone, &handset, before).await;
        self.put_back(&*handset, before, &result).await;
        result
    }

    /// Everything that is done while the phone is open.
    async fn on_phone(
        &self,
        phone: &PhoneId,
        handset: &Arc<dyn crate::world::Handset>,
        before: Presence,
    ) -> std::result::Result<Result, Outcome> {
        let job = Job { unattended: before.locked || !before.awake, ..self.job(phone)? };
        let models = match self.desk.models_for(self.wish.task().models.as_deref()).await {
            Ok(models) => models,
            // What is known already can be done without anybody to ask.
            Err(failure) if job.route.is_some() => {
                tracing::warn!(%failure, "going on without a model");
                Models::default()
            }
            Err(failure) => return Err(failed(&failure)),
        };
        // The model is loaded while the phone wakes up. Whether it can be reached at all shows when it is asked.
        let warming = tokio::spawn({
            let models = models.clone();
            async move { notices::get_ready(&models).await }
        });
        let begun = Instant::now();
        let took = |what: &str| tracing::debug!(millis = begun.elapsed().as_millis() as u64, "{what}");
        let opened = self.open(phone, &**handset).await;
        if opened.is_err() {
            warming.abort();
        }
        let camera = opened?;
        took("the phone is open");
        let guard = self.desk.guard(&**handset).await.map_err(|failure| failed(&failure))?;
        self.leave_what_is_out_of_bounds(&**handset, &guard).await?;
        let hold = self.hold(&**handset, &guard).await?;
        took("the phone is ours");
        let film = camera.and_then(|camera| self.film(camera));
        took("the pilot begins");
        let pilot_began = Instant::now();
        let companion = Companion::new(self, handset.clone(), pilot_began);
        companion.look_ahead();
        let waiting = companion.waiting();

        let limit = job.limits.time + GRACE;
        let work = tokio::spawn({
            let (pilot, handset, stop) = (self.desk.world.pilot.clone(), handset.clone(), self.stop.clone());
            async move { pilot.run(job, handset.as_phone(), &models, &guard, &companion, &stop).await }
        });
        let abort = work.abort_handle();
        let done = async {
            tokio::pin!(work);
            loop {
                tokio::select! {
                    report = &mut work => return Some(report),
                    () = waiting.out_of_time(pilot_began, limit) => return None,
                    _ = hold.taken_over(), if self.stop.reason().is_none() => {
                        self.stop.now("Somebody touched the phone.");
                    }
                }
            }
        };
        let done = done.await;
        abort.abort();
        took("the pilot has ended");
        if let Some(film) = film {
            self.end_film(film, pilot_began).await;
        }
        hold.end().await;
        took("the phone is let go");
        match done {
            Some(Ok(report)) => Ok(Result { outcome: report.outcome.clone(), report: Some(report) }),
            Some(Err(stumbled)) => {
                // What it says about itself may quote a screen. The place is in the log already.
                tracing::error!(panicked = stumbled.is_panic(), "the pilot has stumbled");
                Err(Outcome::Failed("Tactotum has stumbled over a mistake of its own.".to_owned()))
            }
            None => {
                Err(Outcome::Failed(format!("It took longer than {} minutes.", self.wish.task().minutes)))
            }
        }
    }

    fn job(&self, phone: &PhoneId) -> std::result::Result<Job, Outcome> {
        let task = self.wish.task();
        let wrong = |failure| failed(&failure);
        let route = self.desk.store.database.route(&task.id).map_err(told).map_err(wrong)?;
        tracing::debug!(phone = phone.0, known = route.is_some(), "the pilot takes over");
        Ok(Job {
            instructions: task.instructions.clone(),
            allowed: task.allowed.clone(),
            // The route of other instructions leads elsewhere.
            route: route.filter(|route| route.instructions.trim() == task.instructions.trim()),
            memory: self.desk.remembered(task).map_err(wrong)?,
            now: self.desk.world.clock.zone().to_datetime(self.desk.now()),
            unattended: false,
            limits: Limits { time: Duration::from_mins(u64::from(task.minutes)), ..Limits::default() },
        })
    }

    /// Writes everything down, tells everybody, and throws old things away.
    async fn write_down(&self, result: Result) -> std::result::Result<(), Failure> {
        let ended = self.desk.now().max(self.began);
        let mut run = {
            let mut state = self.desk.state();
            let Some(running) = state.running.get_mut(&self.id) else { return Ok(()) };
            running.question = None;
            running.run.clone()
        };
        if let Some(report) = &result.report {
            run.effort = report.effort;
            run.models.clone_from(&report.models);
        }
        run.ended = Some(ended);
        run.outcome = Some(said_plainly(result.outcome));
        let remembered = match result.report {
            Some(report) => self.remember(report, ended).await,
            None => Ok(()),
        };
        let written = self.desk.store.database.put_run(&run).map_err(told);
        let database = &self.desk.store.database;
        if let Some(Outcome::Skipped(_)) = &run.outcome
            && self.wish.task().in_use == WhenInUse::Skip
        {
            // That is what its owner has asked for.
            let _ = database.see_run(Some(&run.id));
        }
        self.desk.state().running.remove(&self.id);
        self.desk.tell(News::Ended(Box::new(run.clone())));
        if run.outcome.as_ref().is_some_and(Outcome::wants_attention) {
            self.desk.attention_has_changed();
        }
        if run.task.is_some() {
            self.desk.tell(News::Tasks);
        }
        notices::after(&self.desk, &run, self.wish.is_due());
        self.desk.tidy()?;
        remembered.and(written)
    }

    /// The route, the notebook and the journal.
    async fn remember(&self, report: Report, at: Timestamp) -> std::result::Result<(), Failure> {
        let task = self.wish.task();
        let still_there = !matches!(self.wish, Wish::Once(_)) && self.desk.task(&task.id).is_ok();
        let database = &self.desk.store.database;
        match report.route {
            RouteNews::Keep(route) if still_there => {
                database.put_route(&task.id, Some(&route)).map_err(told)?;
            }
            RouteNews::Forget => database.put_route(&task.id, None).map_err(told)?,
            _ => {}
        }
        let Some(name) = notebook_of(task) else { return Ok(()) };
        if let Some(text) = report.notebook {
            self.desk.write_notebook(&Notebook { name: name.clone(), text }, Some(&self.id))?;
        }
        if let Some(text) = report.journal {
            self.desk.write_journal(&name, JournalEntry { run: self.id.clone(), at, text }).await?;
        }
        Ok(())
    }
}

/// Outcomes are shown alone, so they are sentences.
fn said_plainly(outcome: Outcome) -> Outcome {
    match outcome {
        Outcome::Done(why) => Outcome::Done(sentence(&why)),
        Outcome::Failed(why) => Outcome::Failed(sentence(&why)),
        Outcome::Money(why) => Outcome::Money(sentence(&why)),
        Outcome::NeedsYou(why) => Outcome::NeedsYou(sentence(&why)),
        Outcome::Declined(why) => Outcome::Declined(sentence(&why)),
        Outcome::Stopped(why) => Outcome::Stopped(sentence(&why)),
        Outcome::Skipped(why) => Outcome::Skipped(sentence(&why)),
    }
}
