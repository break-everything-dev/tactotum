//! A run from its beginning to its end, and everything that it knows on the way.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
    time::{Duration, Instant as RealInstant},
};

use tactotum_core::{
    guard::{Guard, belongs_to_all},
    phone::App,
    ports::{Model, ModelError, Phone, PhoneError, Question},
    route::Route,
    run::{Effort, Outcome, Step},
    screen::Screen,
};
use tokio::time::Instant;

use crate::{Company, Job, Models, Report, circles::Circles, drafts::OnItsWay, learn_route, trace::Deed};

/// What ends a run before its time. A run that goes on returns `Ok`.
pub type Going<T> = Result<T, Outcome>;

/// A run that is going on.
pub struct Flight<'a> {
    pub job: Job,
    pub phone: &'a dyn Phone,
    pub models: &'a Models,
    pub guard: &'a Guard,
    pub company: &'a dyn Company,
    pub began: Instant,
    /// For so long the run has waited for its owner. That does not count.
    pub waited_for_owner: Duration,
    /// Filled in when somebody asks for it.
    pub apps: Option<Arc<[App]>>,
    pub steps: Vec<Step>,
    /// A step that has been done, and whose end is not in sight yet.
    pub open_step: Option<(Step, Instant)>,
    pub effort: Effort,
    pub asked: Vec<String>,
    pub trace: Vec<Deed>,
    /// Steps of the known route that did not have to be done today, but may have to tomorrow.
    pub spared: BTreeSet<usize>,
    /// What the model is told about what has happened.
    pub history: Vec<String>,
    pub circles: Circles,
    /// What the owner has just permitted. It is good for one gesture, and used up by it.
    pub granted: Option<String>,
    /// What has been sent in this run and to whom, with the place in the trace. The same is not sent twice.
    pub sent: BTreeMap<String, usize>,
    /// It was said to be done, by a model or by a route, and was not.
    pub is_false: bool,
    /// The last message, until somebody has seen that it has gone.
    pub on_its_way: Option<OnItsWay>,
    /// Texts behind which the app had put something, and that were written once more for that.
    pub straightened: BTreeSet<String>,
    /// Texts that were taken out of their fields again, with the length of the trace at that time.
    pub withdrawn: Vec<(usize, String)>,
    /// After so many steps the model was asked not to leave a page that it had just reached.
    pub asked_to_stay: Option<usize>,
    /// It has been brought back once from a page on which only the owner can go on.
    pub turned_back: bool,
    /// Pages that it has left like that.
    pub left: BTreeSet<u64>,
    /// How often the model wanted to touch something that it must not.
    pub refused: u32,
    /// The model wanted to pay, after so many steps, and what it was told.
    pub wanted_to_pay: Option<(usize, String)>,
    /// How often something was gone when it was to be touched.
    pub missed: u32,
    /// Steps that have to be decided anew each time, in words.
    pub anew: BTreeSet<String>,
    /// The route has led to the goal, without any help.
    pub walked_alone: bool,
    /// What came of the memory.
    pub notebook: Option<String>,
    pub journal: Option<String>,
}

impl<'a> Flight<'a> {
    pub fn new(
        job: Job,
        phone: &'a dyn Phone,
        models: &'a Models,
        guard: &'a Guard,
        company: &'a dyn Company,
    ) -> Self {
        Self {
            job,
            phone,
            models,
            guard,
            company,
            began: Instant::now(),
            waited_for_owner: Duration::ZERO,
            apps: None,
            steps: Vec::new(),
            open_step: None,
            effort: Effort::default(),
            asked: Vec::new(),
            trace: Vec::new(),
            spared: BTreeSet::new(),
            history: Vec::new(),
            circles: Circles::default(),
            granted: None,
            sent: BTreeMap::new(),
            is_false: false,
            on_its_way: None,
            straightened: BTreeSet::new(),
            withdrawn: Vec::new(),
            asked_to_stay: None,
            turned_back: false,
            left: BTreeSet::new(),
            refused: 0,
            wanted_to_pay: None,
            missed: 0,
            anew: BTreeSet::new(),
            walked_alone: false,
            notebook: None,
            journal: None,
        }
    }

    /// Does the job, whichever way.
    pub async fn fly(&mut self) -> Outcome {
        let outcome = match self.reach_the_goal().await {
            Ok(outcome) | Err(outcome) => outcome,
        };
        let outcome = match outcome {
            // Whatever a model says: nothing was bought, so this is not done.
            Outcome::Done(say) if self.is_for_the_till() => {
                Outcome::Money(format!("I do not pay for anything, so the rest is up to you. {say}"))
            }
            Outcome::Done(say) => self.done_without_sending(say),
            // It has got no further since then, so that is where it has ended, however it was said.
            Outcome::Failed(_) if self.stuck_at_the_till().is_some() => {
                let why = self.stuck_at_the_till().unwrap_or_default();
                Outcome::Money(format!("I do not pay for anything, so the rest is up to you: {why}."))
            }
            outcome => outcome,
        };
        let outcome = self.tidy_up(outcome).await;
        let outcome = self.with_what_has_gone(outcome);
        self.close_step();
        self.keep_the_end(&outcome).await;
        self.remember(&outcome).await;
        outcome
    }

    /// The last thing that the model wanted was to pay.
    fn stuck_at_the_till(&self) -> Option<String> {
        self.wanted_to_pay.as_ref().filter(|(at, _)| *at == self.trace.len()).map(|(_, why)| why.clone())
    }

    /// Lets the company keep a picture of how it has ended. Not of a till, and not of what its owner is doing.
    async fn keep_the_end(&mut self, outcome: &Outcome) {
        if matches!(outcome, Outcome::Stopped(_) | Outcome::Skipped(_)) {
            return;
        }
        if self.look().await.is_ok_and(|screen| self.guard.about_money(&screen).is_none()) {
            self.company.ended().await;
        }
    }

    async fn reach_the_goal(&mut self) -> Going<Outcome> {
        let known = self.job.route.take().filter(|route| self.fits(route));
        let Some(route) = known else { return self.work_it_out().await };
        let outcome = self.walk(&route).await;
        self.job.route = Some(route);
        outcome
    }

    /// The route was made for these instructions and by a program that thought as we do.
    fn fits(&self, route: &Route) -> bool {
        route.version == tactotum_core::route::VERSION
            && route.instructions.trim() == self.job.instructions.trim()
            && !route.steps.is_empty()
    }

    /// What there is to tell about the run.
    pub fn report(mut self, outcome: Outcome) -> Report {
        self.close_step();
        let route = learn_route::news(&self, &outcome);
        let journal = self.journal.or_else(|| self.job.memory.as_ref().map(|_| Self::plain_entry(&outcome)));
        Report {
            outcome,
            steps: self.steps,
            effort: self.effort,
            route,
            notebook: self.notebook,
            journal,
            models: self.asked,
        }
    }

    /// The time or the steps are used up.
    pub fn within_limits(&self) -> Going<()> {
        if self.time_left().is_zero() {
            let minutes = self.job.limits.time.as_secs().div_ceil(60);
            return Err(Outcome::Failed(format!(
                "It was not done after {minutes} minutes, so I have given up."
            )));
        }
        if self.steps.len() as u32 >= self.job.limits.steps {
            return Err(Outcome::Failed(format!(
                "It was not done after {} steps, so I have given up.",
                self.steps.len()
            )));
        }
        Ok(())
    }

    /// How long the run may still take.
    pub fn time_left(&self) -> Duration {
        (self.job.limits.time + self.waited_for_owner).saturating_sub(self.began.elapsed())
    }

    /// The apps that can be opened. Asked for only once, and only if somebody wants to know.
    pub async fn apps(&mut self) -> Going<Arc<[App]>> {
        if let Some(apps) = &self.apps {
            return Ok(Arc::clone(apps));
        }
        let apps = self.phone.apps().await.map_err(|error| lost(&error))?;
        // Nobody needs to be tempted by the name of a bank.
        let apps: Arc<[App]> =
            apps.into_iter().filter(|app| self.guard.app(&app.package).is_none()).collect();
        self.apps = Some(Arc::clone(&apps));
        Ok(apps)
    }

    /// What people call an app.
    pub async fn label(&mut self, package: &str) -> Going<String> {
        let apps = self.apps().await?;
        let label = apps.iter().find(|app| app.package == package).map(|app| app.label.clone());
        let otherwise = || {
            if package.contains("launcher") || package.contains(".home") {
                "the home screen"
            } else if belongs_to_all(package) {
                "Android"
            } else {
                package
            }
            .to_owned()
        };
        Ok(label.filter(|label| !label.is_empty()).unwrap_or_else(otherwise))
    }

    /// What people call the app in front. A page that it has borrowed, such as the list of default apps in the settings,
    /// goes by the name of the one that shows it, unless its own app is known to everybody.
    pub async fn in_front(&mut self, screen: &Screen) -> Going<String> {
        let has_icon = |apps: &[App], package: &str| apps.iter().any(|app| app.package == package);
        let apps = self.apps().await?;
        let shown_by =
            screen.shown_by().filter(|by| !has_icon(&apps, &screen.package) && has_icon(&apps, by));
        self.label(shown_by.unwrap_or(&screen.package)).await
    }

    /// Asks a model and counts what it takes.
    pub async fn ask(
        &mut self,
        model: &Arc<dyn Model>,
        question: &Question,
        what: &str,
    ) -> Going<serde_json::Value> {
        let name = model.name();
        self.company.busy(what);
        let began = RealInstant::now();
        let mut tries = 0;
        loop {
            tries += 1;
            self.effort.questions += 1;
            let answer = tokio::time::timeout(self.time_left(), model.ask(question)).await;
            if !self.asked.contains(&name) {
                self.asked.push(name.clone());
            }
            match answer {
                Ok(Ok(answer)) => {
                    self.effort.tokens_read += answer.tokens_read;
                    self.effort.tokens_written += answer.tokens_written;
                    self.company.effort(self.effort);
                    tracing::debug!(
                        model = name,
                        read = answer.tokens_read,
                        remembered = answer.tokens_remembered,
                        written = answer.tokens_written,
                        millis = began.elapsed().as_millis() as u64,
                        "a model has answered"
                    );
                    return Ok(answer.value);
                }
                Ok(Err(error)) => {
                    tracing::warn!(model = name, %error, "a model has not answered");
                    let hopeless = matches!(error, ModelError::NotAllowed(_) | ModelError::NoSuchModel(_));
                    if hopeless || tries >= 2 {
                        return Err(Outcome::Failed(format!("I could not go on without a model: {error}.")));
                    }
                    if let ModelError::Busy(wait) = error {
                        tokio::time::sleep(
                            wait.unwrap_or(Duration::from_secs(5)).min(Duration::from_secs(30)),
                        )
                        .await;
                    }
                }
                Err(_) => {
                    return Err(self
                        .within_limits()
                        .err()
                        .unwrap_or_else(|| Outcome::Failed("The model took too long.".into())));
                }
            }
        }
    }

    /// The model that decides about the next step.
    pub fn decider(&self) -> Going<Arc<dyn Model>> {
        self.models.decide.clone().ok_or_else(|| {
            Outcome::Failed("No model has been chosen, and I do not know yet how this is done.".into())
        })
    }

    /// What is on the screen now.
    pub async fn look(&mut self) -> Going<Screen> {
        match self.phone.look().await {
            Ok(screen) => Ok(screen),
            // A cable that is loose for a moment is no reason to give up.
            Err(PhoneError::Lost(_)) => {
                tokio::time::sleep(Duration::from_secs(1)).await;
                self.phone.look().await.map_err(|error| lost(&error))
            }
            Err(error) => Err(lost(&error)),
        }
    }
}

/// The run cannot go on because of the phone.
pub fn lost(error: &PhoneError) -> Outcome {
    match error {
        PhoneError::TakenOver => Outcome::Stopped("Somebody is using the phone.".into()),
        PhoneError::OutOfBounds(app) => Outcome::Money(format!("{app} deals with money.")),
        error => Outcome::Failed(format!("{}.", capital(&error.to_string()))),
    }
}

/// With a capital at the beginning, as sentences have one.
pub fn capital(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}
