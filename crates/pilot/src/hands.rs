//! Doing something to the phone: past the guard, with a note of it, and waiting until the screen has followed.

use std::time::Duration;

use tactotum_core::{
    gesture::{Gesture, Target},
    guard::Refusal,
    ports::{PhoneError, Settled},
    route::{RouteDeed, landmarks},
    run::{Outcome, Source, Step},
    screen::Screen,
};
use tokio::time::Instant;

use crate::{
    flight::{Flight, Going, capital, lost},
    obstacles::{is_loading, is_locked, needs_a_person, way_past},
    trace::Deed,
};

/// So long nothing may change before we look again.
const QUIET: Duration = Duration::from_millis(100);
/// After so long we look, whether everything stands still or not.
const PEEK: Duration = Duration::from_millis(250);
/// A gesture that has changed nothing after this time has changed nothing.
const NO_EFFECT: Duration = Duration::from_millis(1_200);
/// The longest that we wait for something that keeps moving.
const RESTLESS: Duration = Duration::from_millis(2_500);
/// The longest that we wait for something that says it is loading.
const LOADING: Duration = Duration::from_secs(12);

/// Something to be done.
#[derive(Debug, Clone)]
pub struct Act {
    pub gesture: Gesture,
    /// The same in a form that means something on another screen.
    pub deed: RouteDeed,
    pub why: Option<String>,
    pub source: Source,
    /// How long it took to decide.
    pub decided: Duration,
    pub known: Option<usize>,
    pub instead_of: Option<usize>,
    pub aside: bool,
}

/// What came of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Did {
    /// It is done.
    Yes,
    /// Nothing was touched, because what was meant is gone or another window is in front. Look again.
    TooLate,
    /// It must not be done. What to tell the model.
    MustNot(String),
}

impl Flight<'_> {
    /// Does something, if it may be done.
    pub async fn act(&mut self, screen: &Screen, act: Act) -> Going<Did> {
        self.within_limits()?;
        let words = act.deed.in_words();
        let mut allowed = self.job.allowed.clone();
        let cleared = loop {
            let refusal = match self.guard.clear(screen, act.gesture.clone(), &allowed) {
                Ok(cleared) => break cleared,
                Err(refusal) => refusal,
            };
            tracing::info!(%refusal, words, "the guard has said no");
            match &refusal {
                Refusal::Send(_) if !allowed.send => {
                    self.ask_owner(&words, screen).await?;
                    allowed.send = true;
                }
                Refusal::Delete(_) if !allowed.delete => {
                    self.ask_owner(&words, screen).await?;
                    allowed.delete = true;
                }
                Refusal::Pay(what) | Refusal::NotThisApp(what)
                    if act.source == Source::Model && self.refused < 1 =>
                {
                    self.refused += 1;
                    let why = if matches!(refusal, Refusal::Pay(_)) {
                        "costs money"
                    } else {
                        "is not allowed in this task"
                    };
                    return Ok(Did::MustNot(format!("{what} {why} and was not touched. Never try it again")));
                }
                _ => return Err(refused(&refusal)),
            }
        };
        self.close_step();
        let number = self.steps.len() as u32 + 1;
        let picture = self.company.before(number);
        let at = self.began.elapsed();
        match self.phone.act(&cleared).await {
            Ok(()) => {}
            Err(PhoneError::ScreenChanged | PhoneError::Gone) => return Ok(Did::TooLate),
            Err(PhoneError::NoSuchApp(app)) => return Ok(Did::MustNot(format!("{app} cannot be opened"))),
            Err(error) => return Err(lost(&error)),
        }
        let touched = touched(screen, &act.gesture);
        let step = Step {
            number,
            at_millis: at.as_millis() as u64,
            what: done(&act.deed),
            why: act.why.filter(|why| !why.is_empty()),
            source: act.source,
            package: screen.package.clone(),
            place: touched.map(|(place, _)| place),
            touched: touched.and_then(|(_, area)| area),
            screen: screen.size,
            decided_millis: act.decided.as_millis() as u64,
            acted_millis: 0,
            picture,
        };
        match act.source {
            Source::Route => self.effort.steps_known += 1,
            Source::Model | Source::Hand => self.effort.steps_decided += 1,
        }
        self.steps.push(step.clone());
        self.open_step = Some((step, Instant::now()));
        self.trace.push(Deed {
            what: act.deed,
            before: screen.clone(),
            after: None,
            known: act.known,
            instead_of: act.instead_of,
            aside: act.aside,
        });
        Ok(Did::Yes)
    }

    /// The task may not do this alone.
    async fn ask_owner(&mut self, words: &str, screen: &Screen) -> Going<()> {
        let what = format!("{words} in {}", self.label(&screen.package).await?);
        if self.permitted.contains(&what) {
            return Ok(());
        }
        self.company.busy("Waiting for you");
        let since = Instant::now();
        let yes = self.company.may(&what).await;
        self.waited_for_owner += since.elapsed();
        if yes {
            self.permitted.insert(what);
            return Ok(());
        }
        Err(Outcome::NeedsYou(format!("I wanted to do this, which the task may not do alone: {what}.")))
    }

    /// The last step is over. Tells everybody how long it took.
    pub fn close_step(&mut self) {
        if let Some((mut step, since)) = self.open_step.take() {
            step.acted_millis = since.elapsed().as_millis() as u64;
            if let Some(kept) = self.steps.last_mut() {
                kept.acted_millis = step.acted_millis;
            }
            self.company.step(&step);
            self.company.effort(self.effort);
        }
    }

    /// Waits until the screen has followed the last gesture and stands still, and looks at it.
    ///
    /// "Stands still" is not taken too seriously: if two looks show the same, a film that plays in between does not
    /// matter.
    pub async fn arrive(&mut self) -> Going<Screen> {
        let since = Instant::now();
        let before = self
            .trace
            .last()
            .filter(|deed| deed.after.is_none())
            .map(|deed| landmarks::fingerprint(&deed.before));
        let mut last = None;
        let screen = loop {
            let settled = self.phone.settle(QUIET, PEEK).await.map_err(|error| lost(&error))?;
            let screen = self.look().await?;
            let print = landmarks::fingerprint(&screen);
            let same = last == Some(print);
            last = Some(print);
            let waited = since.elapsed();
            if is_loading(&screen) && waited < LOADING {
                continue;
            }
            // Before the first change we may still be looking at what was there before.
            let followed = before != Some(print) || waited >= NO_EFFECT;
            if followed && (settled == Settled::Quiet || same) || waited >= RESTLESS {
                break screen;
            }
        };
        self.close_step();
        if let Some(deed) = self.trace.last_mut().filter(|deed| deed.after.is_none()) {
            deed.after = Some(screen.clone());
        }
        Ok(screen)
    }

    /// Ends the run if nobody but the owner can go on here, or if this is about money.
    pub fn check(&self, screen: &Screen) -> Going<()> {
        if is_locked(screen) {
            return Err(Outcome::NeedsYou("The phone is locked.".into()));
        }
        if let Some(refusal) = self.guard.about_money(screen) {
            return Err(refused(&refusal));
        }
        let person = needs_a_person(screen);
        // A sign-in that can be put aside is only an invitation.
        let past = || way_past(&tactotum_core::screen::tree::Tree::new(screen)).is_some();
        match person {
            Some(why) if !past() => Err(Outcome::NeedsYou(why)),
            _ => Ok(()),
        }
    }
}

/// How a run ends that has met with a refusal.
fn refused(refusal: &Refusal) -> Outcome {
    let words = format!("{}.", capital(&refusal.to_string()));
    match refusal {
        Refusal::App { .. } | Refusal::Money(_) | Refusal::Pay(_) => Outcome::Money(words),
        Refusal::OnlyYou(_) | Refusal::Send(_) | Refusal::Delete(_) => Outcome::NeedsYou(words),
        Refusal::NotThisApp(_) => Outcome::Failed(words),
    }
}

/// Where the finger went, and the thing that is there.
fn touched(
    screen: &Screen,
    gesture: &Gesture,
) -> Option<(tactotum_core::screen::Point, Option<tactotum_core::screen::Rect>)> {
    let target = match gesture {
        Gesture::Tap(target) | Gesture::DoubleTap(target) | Gesture::Hold(target) => Some(*target),
        Gesture::Write { target, .. } | Gesture::Scroll { target, .. } => *target,
        Gesture::Swipe { from, .. } => Some(Target::Point(*from)),
        Gesture::Open { .. } | Gesture::Press(_) => None,
    }?;
    match target {
        Target::Point(point) => Some((point, None)),
        Target::Node(id) => screen.node(id).map(|node| (node.bounds.centre(), Some(node.bounds))),
    }
}

/// `Tap “Play”` becomes `Tapped “Play”`.
fn done(deed: &RouteDeed) -> String {
    let words = deed.in_words();
    let past = [
        ("Tap twice", "Tapped twice"),
        ("Tap", "Tapped"),
        ("Open", "Opened"),
        ("Hold", "Held"),
        ("Write", "Wrote"),
        ("Scroll", "Scrolled"),
        ("Swipe", "Swiped"),
        ("Press", "Pressed"),
    ];
    let found =
        past.iter().find_map(|(now, then)| words.strip_prefix(now).map(|rest| format!("{then}{rest}")));
    found.unwrap_or(words)
}
