//! Doing something to the phone: past the guard, with a note of it, and waiting until the screen has followed.

use std::{borrow::Cow, time::Duration};

use tactotum_core::{
    gesture::{Gesture, Key, Target},
    guard::Refusal,
    ports::{PhoneError, Settled},
    route::{Looks, RouteDeed, find, landmarks},
    run::{Outcome, Source, Step},
    screen::{Node, Screen, tree::Tree},
    task::Allowed,
    text::plain,
};
use tokio::time::Instant;

use crate::{
    doubts::NO_ANSWER,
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
/// The longest that we wait for a window that holds nothing yet. The first start of a large app takes long.
pub const STARTING: Duration = Duration::from_secs(30);

/// So often a model may want something that the guard refuses, before the run ends. Nothing of it is ever done, and where
/// money can be spent, the guard also refuses harmless things that it does not know.
const MOST_REFUSED: u32 = 3;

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

impl Act {
    /// One step back, because the model has gone the wrong way.
    pub const fn back(why: String) -> Self {
        Self {
            gesture: Gesture::Press(Key::Back),
            deed: RouteDeed::Press(Key::Back),
            why: Some(why),
            source: Source::Model,
            decided: Duration::ZERO,
            known: None,
            instead_of: None,
            aside: false,
        }
    }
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
    /// Does something, if it may be done. What was decided a while ago is judged by the screen as it is now: a price may
    /// have come up while a model was thinking, or while the owner was asked.
    pub async fn act(&mut self, screen: &Screen, act: Act) -> Going<Did> {
        self.within_limits()?;
        let words = act.deed.in_words();
        let mut allowed = self.job.allowed.clone();
        let (mut screen, mut act) = (Cow::Borrowed(screen), act);
        if act.source == Source::Model {
            let Some((now, gesture)) = self.look_again(&screen, &act.gesture).await? else {
                return Ok(Did::TooLate);
            };
            (screen, act.gesture) = (Cow::Owned(now), gesture);
        }
        let sending = self.sending(&screen, &act.gesture, &words).await?;
        if let Some(&at) = sending.as_ref().and_then(|what| self.sent.get(what))
            // In many apps the enter key does not send. If nothing at all has come of it, the "yes" for it still counts.
            && self.trace.get(at).is_some_and(Deed::was_in_vain)
        {
            self.granted = sending.as_ref().and_then(|what| self.sent.remove(what).map(|_| what.clone()));
        }
        if let Some(what) = sending.as_ref().filter(|what| self.sent.contains_key(*what)) {
            // One "yes" and one task are good for one message, however sure the model is that it needs another.
            return Ok(Did::MustNot(format!(
                "{what}: this has been done already in this run, and is not done twice"
            )));
        }
        let cleared = loop {
            let refusal = match self.guard.clear(&screen, act.gesture.clone(), &allowed) {
                Ok(cleared) => break cleared,
                Err(refusal) => refusal,
            };
            // What is on the screen belongs into the log only if somebody asks for all of it.
            tracing::debug!(%refusal, words, "the guard has said no");
            match &refusal {
                Refusal::Send(_) if !allowed.send && self.answers_in_the_wrong_place(act.source) => {
                    return Ok(Did::MustNot(NO_ANSWER.to_owned()));
                }
                Refusal::Send(_) if !allowed.send => {
                    let what = sending.clone().unwrap_or_else(|| words.clone());
                    self.ask_owner(what).await?;
                    allowed.send = true;
                }
                Refusal::Delete(_) if !allowed.delete => {
                    let what = self.in_context(&screen, &words).await?;
                    self.ask_owner(what).await?;
                    allowed.delete = true;
                }
                Refusal::Pay(_) | Refusal::NotThisApp(_) | Refusal::Blind(_)
                    if act.source == Source::Model && self.refused < MOST_REFUSED =>
                {
                    self.refused += 1;
                    return Ok(Did::MustNot(format!("{words} was not done: {refusal}. Never try it again")));
                }
                _ => return Err(refused(&refusal)),
            }
            let Some((now, gesture)) = self.look_again(&screen, &act.gesture).await? else {
                return Ok(Did::TooLate);
            };
            (screen, act.gesture) = (Cow::Owned(now), gesture);
        };
        let screen = screen.as_ref();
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
        // Now it is done, so nothing that was permitted for it is left.
        self.granted = None;
        let at_the_end = self.trace.len();
        self.sent.extend(sending.filter(|what| what.starts_with("Send ")).map(|what| (what, at_the_end)));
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

    /// The screen as it is now, and the same gesture on it. Nothing if what was meant is not there any more, or if
    /// something else lies at its place.
    async fn look_again(&mut self, before: &Screen, gesture: &Gesture) -> Going<Option<(Screen, Gesture)>> {
        let now = self.look().await?;
        if now.generation != before.generation || now.package != before.package {
            return Ok(None);
        }
        let (then, tree) = (Tree::new(before), Tree::new(&now));
        let same = |target: Target| match target {
            Target::Node(id) => {
                let looks = Looks::of(&then, id)?;
                find(&tree, &looks).map(|found| Target::Node(found.node))
            }
            // Nobody knows what a model has seen in a picture. But what lies there in the list must not have changed.
            Target::Point(point) => {
                let there = |tree: &Tree<'_>| tree.at(point).map(|id| tree.texts(id).join(" "));
                (there(&then) == there(&tree)).then_some(target)
            }
        };
        let focus = |screen: &Screen| {
            screen.nodes.iter().find(|node| node.focused).map(|node| (node.name.clone(), node.hint.clone()))
        };
        let gesture = match gesture.clone() {
            Gesture::Tap(target) => same(target).map(Gesture::Tap),
            Gesture::DoubleTap(target) => same(target).map(Gesture::DoubleTap),
            Gesture::Hold(target) => same(target).map(Gesture::Hold),
            Gesture::Write { target: Some(target), text, replace } => {
                same(target).map(|target| Gesture::Write { target: Some(target), text, replace })
            }
            Gesture::Scroll { target: Some(target), direction } => {
                same(target).map(|target| Gesture::Scroll { target: Some(target), direction })
            }
            enter @ Gesture::Press(Key::Enter) => (focus(before) == focus(&now)).then_some(enter),
            other => Some(other),
        };
        Ok(gesture.map(|gesture| (now, gesture)))
    }

    /// If this sends something: what, and to whom, in words on which its owner can decide.
    async fn sending(&mut self, screen: &Screen, gesture: &Gesture, words: &str) -> Going<Option<String>> {
        let everything_else = Allowed { send: false, delete: true, apps: Vec::new() };
        if !matches!(self.guard.clear(screen, gesture.clone(), &everything_else), Err(Refusal::Send(_))) {
            return Ok(None);
        }
        let fields = screen
            .nodes
            .iter()
            .filter(|node| node.editable && !node.password && !node.text.trim().is_empty());
        let written: Vec<&Node> = fields.filter(|node| node.text != node.hint).collect();
        let message = written.iter().find(|node| node.focused).or_else(|| written.last());
        let what =
            message.map_or_else(|| words.to_owned(), |node| format!("Send “{}”", plain(&node.text, 100)));
        self.in_context(screen, &what).await.map(Some)
    }

    /// The same with the app and the title of its page: `Send “Hello” in Chatter (Robin)`.
    async fn in_context(&mut self, screen: &Screen, what: &str) -> Going<String> {
        let app = self.label(&screen.package).await?;
        let app = plain(&app, 40);
        let tree = Tree::new(screen);
        // The first thing that can be read and not touched is the title of a page, or the question of a dialogue.
        let mut texts =
            screen.iter().filter(|(id, node)| !node.says().is_empty() && tree.touched(*id).is_none());
        let title = texts.next().map(|(_, node)| plain(node.says(), 40)).filter(|title| *title != app);
        Ok(title.map_or_else(|| format!("{what} in {app}"), |title| format!("{what} in {app} ({title})")))
    }

    /// The task may not do this alone.
    async fn ask_owner(&mut self, what: String) -> Going<()> {
        // The last answer still counts if nothing has come of it because the screen had changed.
        if self.granted.as_ref() == Some(&what) {
            return Ok(());
        }
        self.company.busy("Waiting for you");
        let since = Instant::now();
        let yes = self.company.may(&what).await;
        self.waited_for_owner += since.elapsed();
        if yes {
            self.granted = Some(what);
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
            if self.is_starting(&screen, waited).await? {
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

    /// An app has been opened, and what was in front before still is. Starting one is quiet for a while before its window
    /// comes. If something else comes instead, such as a question about permissions, there is nothing more to wait for.
    pub fn is_opening(&self, screen: &Screen) -> bool {
        self.trace.last().filter(|deed| deed.after.is_none()).is_some_and(|deed| {
            let package = &screen.package;
            matches!(&deed.what, RouteDeed::Open { package: wanted, .. } if wanted != package)
                && deed.before.package == *package
        })
    }

    /// An app is still coming up. Ends the run if nothing has come for [`STARTING`].
    pub async fn is_starting(&mut self, screen: &Screen, waited: Duration) -> Going<bool> {
        let is_opening = self.is_opening(screen);
        if !screen.blank && !is_opening {
            return Ok(false);
        }
        if waited < STARTING {
            return Ok(true);
        }
        let opened = self.trace.last().filter(|_| is_opening).and_then(|deed| match &deed.what {
            RouteDeed::Open { label, .. } => Some(plain(label, 40)),
            _ => None,
        });
        if let Some(app) = opened {
            return Err(Outcome::Failed(format!("{app} did not open within half a minute.")));
        }
        let app = self.label(&screen.package).await?;
        Err(Outcome::Failed(format!("{app} has not shown anything for half a minute.")))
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
        let past = || way_past(&Tree::new(screen)).is_some();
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
        Refusal::NotThisApp(_) | Refusal::Blind(_) => Outcome::Failed(words),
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
