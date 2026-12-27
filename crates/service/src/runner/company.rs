//! Keeps the pilot company during a run: writes down what it does, takes pictures, and carries its questions to the
//! owner.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use jiff::SignedDuration;
use tactotum_core::memory::JournalEntry;
use tactotum_core::run::{Effort, RunId, Step};
use tactotum_pilot::{Answer, Company};
use tactotum_protocol::{News, Question};
use tactotum_store::RunFolder;
use tokio::sync::oneshot;
use tokio::time::Instant;

use super::Runner;
use crate::desk::{Desk, notebook_of};
use crate::notices;
use crate::world::Handset;

/// The owner has at least this long to answer, and longer if the task may take longer. The phone waits meanwhile, and its
/// screen stays on.
const PATIENCE: Duration = Duration::from_mins(15);
/// Nobody waits longer than this for a picture of how it has ended.
const LAST_PICTURE: Duration = Duration::from_secs(2);
/// The longer side of the pictures of single steps.
const PICTURE: u32 = 960;
/// So many entries of the journal are found at once.
const FOUND: u32 = 5;

/// How long a run has waited for its owner. That does not count towards the time that it may take.
#[derive(Default)]
pub struct Waiting(Mutex<Waited>);

#[derive(Default)]
struct Waited {
    before: Duration,
    since: Option<Instant>,
}

impl Waiting {
    /// Returns when a run that has begun then has worked for longer than it may.
    pub async fn out_of_time(&self, began: Instant, limit: Duration) {
        loop {
            let (left, waits) = {
                let waited = self.waited();
                let now = waited.since.map_or(Duration::ZERO, |since| since.elapsed());
                ((limit + waited.before + now).saturating_sub(began.elapsed()), waited.since.is_some())
            };
            if left.is_zero() && !waits {
                return;
            }
            // While it waits, the end moves away.
            tokio::time::sleep(left.max(Duration::from_secs(1))).await;
        }
    }

    fn begin(&self) {
        self.waited().since = Some(Instant::now());
    }

    fn end(&self) {
        let mut waited = self.waited();
        let now = waited.since.take().map_or(Duration::ZERO, |since| since.elapsed());
        waited.before += now;
    }

    fn waited(&self) -> MutexGuard<'_, Waited> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The company of one run.
pub struct Companion {
    desk: Arc<Desk>,
    run: RunId,
    title: String,
    notebook: Option<String>,
    /// How long the owner has to answer.
    patience: Duration,
    waiting: Arc<Waiting>,
    handset: Arc<dyn Handset>,
    /// When the pilot took over.
    began: Instant,
    step_began: Mutex<Option<Instant>>,
    /// Where pictures go. `None` if the task wants no film: then there are no pictures either.
    folder: Option<RunFolder>,
    /// The latest picture, taken while nobody waited for it.
    picture: Arc<Mutex<Option<Vec<u8>>>>,
}

impl Companion {
    pub fn new(runner: &Runner, handset: Arc<dyn Handset>, began: Instant) -> Self {
        let task = runner.wish.task();
        // The pictures of the steps are there even if the film begins late or not at all.
        let folder = task.film.then(|| runner.desk.store.films.of(&runner.id).ok()).flatten();
        let folder = folder.filter(|folder| folder.prepare().is_ok());
        Self {
            desk: runner.desk.clone(),
            run: runner.id.clone(),
            title: if task.title.is_empty() { "What you wanted".to_owned() } else { task.title.clone() },
            notebook: notebook_of(task),
            patience: PATIENCE.max(Duration::from_mins(u64::from(task.minutes))),
            waiting: Arc::default(),
            handset,
            began,
            step_began: Mutex::default(),
            folder,
            picture: Arc::default(),
        }
    }

    pub fn waiting(&self) -> Arc<Waiting> {
        self.waiting.clone()
    }

    /// Takes a picture on the side, for the step that comes next. If it is not ready by then, there is none: nobody
    /// waits for it.
    pub fn look_ahead(&self) {
        if self.folder.is_none() {
            return;
        }
        let (handset, place) = (self.handset.clone(), self.picture.clone());
        *place.lock().unwrap_or_else(PoisonError::into_inner) = None;
        tokio::spawn(async move {
            if let Ok(picture) = handset.picture(PICTURE).await {
                *place.lock().unwrap_or_else(PoisonError::into_inner) = Some(picture.bytes);
            }
        });
    }
}

#[async_trait]
impl Company for Companion {
    fn busy(&self, what: &str) {
        self.desk.tell(News::Busy { run: self.run.clone(), what: what.to_owned() });
    }

    fn before(&self, number: u32) -> bool {
        *self.step_began.lock().unwrap_or_else(PoisonError::into_inner) = Some(Instant::now());
        let Some(picture) = self.picture.lock().unwrap_or_else(PoisonError::into_inner).take() else {
            return false;
        };
        let Some(folder) = self.folder.clone() else { return false };
        // The disk may be slow, and nobody should wait for it.
        tokio::task::spawn_blocking(move || {
            if let Err(error) = folder.put_picture(number, &picture) {
                tracing::warn!(%error, "a picture is lost");
            }
        });
        true
    }

    fn step(&self, step: &Step) {
        let mut step = step.clone();
        if let Some(began) = self.step_began.lock().unwrap_or_else(PoisonError::into_inner).take() {
            step.at_millis = began.saturating_duration_since(self.began).as_millis() as u64;
        }
        if let Some(running) = self.desk.state().running.get_mut(&self.run) {
            running.steps.push(step.clone());
        }
        if let Err(error) = self.desk.store.database.put_step(&self.run, &step) {
            tracing::warn!(%error, "a step could not be written down");
        }
        self.desk.tell(News::Step { run: self.run.clone(), step: Box::new(step) });
        self.look_ahead();
    }

    fn effort(&self, effort: Effort) {
        if let Some(running) = self.desk.state().running.get_mut(&self.run) {
            running.run.effort = effort;
        }
    }

    async fn may(&self, what: &str) -> Answer {
        let what = tactotum_core::text::plain(what, 200);
        let until = self.desk.now();
        let until =
            until.checked_add(SignedDuration::try_from(self.patience).unwrap_or_default()).unwrap_or(until);
        let question = Question { run: self.run.clone(), what: what.clone(), until };
        let (answer, mut answered) = oneshot::channel();
        if let Some(running) = self.desk.state().running.get_mut(&self.run) {
            running.question = Some((question.clone(), answer));
        }
        self.desk.tell(News::Asks(question));
        let on_desktop = notices::question(&self.desk, &self.run, &self.title, &what);
        // The notice answers through the desk like everybody else, and goes when there is an answer.
        let asked = async {
            tokio::select! {
                answer = &mut answered => return answer,
                () = on_desktop => {}
            }
            answered.await
        };
        self.waiting.begin();
        let answer = tokio::time::timeout(self.patience, asked).await;
        self.waiting.end();
        if answer.is_err() {
            if let Some(running) = self.desk.state().running.get_mut(&self.run) {
                running.question = None;
            }
            self.desk.tell(News::Answered { run: self.run.clone() });
        }
        match answer {
            Ok(Ok(true)) => Answer::Yes,
            Ok(Ok(false)) => Answer::No,
            Ok(Err(_)) | Err(_) => Answer::Nobody,
        }
    }

    async fn ended(&self) {
        let Some(folder) = self.folder.clone() else { return };
        let Ok(Ok(picture)) = tokio::time::timeout(LAST_PICTURE, self.handset.picture(PICTURE)).await else {
            tracing::info!("there is no picture of how it has ended");
            return;
        };
        // No step has this number.
        let kept = tokio::task::spawn_blocking(move || folder.put_picture(0, &picture.bytes)).await;
        if !matches!(kept, Ok(Ok(()))) {
            tracing::warn!(?kept, "the last picture is lost");
        }
    }

    async fn search(&self, words: &str) -> Vec<JournalEntry> {
        let Some(notebook) = &self.notebook else { return Vec::new() };
        self.desk.journal(notebook, words, FOUND).await.unwrap_or_default()
    }
}
