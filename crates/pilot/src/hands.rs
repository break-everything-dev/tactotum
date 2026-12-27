//! Doing something to the phone: past the guard, with a note of it, and waiting until the screen has followed.

use std::{borrow::Cow, time::Duration};

use tactotum_core::{
    gesture::{Gesture, Key, Target},
    guard::{Cleared, Field, Refusal},
    ports::{PhoneError, Settled},
    route::{Looks, RouteDeed, find, landmarks},
    run::{Outcome, Source, Step},
    screen::{Node, Screen, tree::Tree},
    text::plain,
    words::quoted,
};
use tokio::time::Instant;

use crate::{
    company::Answer,
    doubts::NO_ANSWER,
    drafts::OnItsWay,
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

    /// It has been done. What comes of it nobody knows yet.
    pub fn into_deed(self, before: &Screen, sends: bool) -> Deed {
        Deed {
            what: self.deed,
            before: before.clone(),
            after: None,
            known: self.known,
            instead_of: self.instead_of,
            aside: self.aside,
            afresh: matches!(self.gesture, Gesture::Open { afresh: true, .. }),
            sends,
            stuck: false,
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
        self.has_gone().await?;
        if act.source == Source::Model {
            if self.forgets_a_message(&screen, &act.gesture) {
                self.empty_our_fields().await?;
            }
            let Some((now, gesture)) = self.look_again(&screen, &act.gesture).await? else {
                return Ok(Did::TooLate);
            };
            (screen, act.gesture) = (Cow::Owned(now), gesture);
        }
        // What its owner has said yes to.
        let mut agreed = None;
        let (cleared, sending) = loop {
            self.spare_their_draft(&screen, &act.gesture).await?;
            let sending = self.sending(&screen, &act.gesture, &words).await?;
            let writes = matches!(act.gesture, Gesture::Write { .. });
            if sending.is_some()
                && !writes
                && (self.take_over(&screen, act.source).await? || self.straighten(&screen).await?)
            {
                let Some((now, gesture)) = self.look_again(&screen, &act.gesture).await? else {
                    return Ok(Did::TooLate);
                };
                (screen, act.gesture) = (Cow::Owned(now), gesture);
                continue;
            }
            if let Some(what) = &sending
                && let Some(why) = self.why_not_send(&screen, what).await?
            {
                return Ok(Did::MustNot(why));
            }
            // Whoever has said yes to one text has not said yes to another that has come into the field meanwhile.
            allowed.send =
                self.job.allowed.send || agreed.is_some() && (sending.is_none() || sending == agreed);
            let refusal = match self.guard.clear(&screen, act.gesture.clone(), &allowed) {
                Ok(cleared) => break (cleared, sending),
                Err(refusal) => refusal,
            };
            // What is on the screen does not belong into a log, and what is written to somebody even less.
            tracing::debug!(reason = refusal.kind(), gesture = kind(&act.gesture), "the guard has said no");
            match &refusal {
                Refusal::Send(_) if !allowed.send && self.answers_in_the_wrong_place(act.source) => {
                    tracing::debug!(reason = "the task does not ask for anything to be sent", "not done");
                    return Ok(Did::MustNot(NO_ANSWER.to_owned()));
                }
                Refusal::Send(_) if !allowed.send => {
                    let what = sending.unwrap_or_else(|| words.clone());
                    self.ask_owner(what.clone()).await?;
                    agreed = Some(what);
                }
                Refusal::Delete(_) if !allowed.delete => {
                    let what = self.in_context(&screen, &words).await?;
                    self.ask_owner(what).await?;
                    allowed.delete = true;
                }
                Refusal::Pay(_) | Refusal::NotThisApp(_) | Refusal::Blind(_)
                    if act.source == Source::Model
                        && self.refused < MOST_REFUSED
                        && !self.insists_on_paying(&refusal) =>
                {
                    self.refused += 1;
                    if matches!(refusal, Refusal::Pay(_)) {
                        self.wanted_to_pay = Some((self.trace.len(), refusal.to_string()));
                    }
                    return Ok(Did::MustNot(format!("{words} was not done: {refusal}. Never try it again")));
                }
                _ => return Err(refused(&refusal)),
            }
            let Some((now, gesture)) = self.look_again(&screen, &act.gesture).await? else {
                return Ok(Did::TooLate);
            };
            (screen, act.gesture) = (Cow::Owned(now), gesture);
        };
        let did = self.perform(&cleared, &screen, act, sending.is_some()).await?;
        if did != Did::Yes {
            return Ok(did);
        }
        // Now it is done, so nothing that was permitted for it is left.
        self.granted = None;
        let at = self.trace.len() - 1;
        if let Some(what) = sending.filter(|what| what.starts_with("Send ")) {
            self.on_its_way = Some(OnItsWay { at, what: what.clone(), since: Instant::now() });
            self.sent.insert(what, at);
        }
        Ok(Did::Yes)
    }

    /// The model has been told that this costs money, has done nothing since, and wants it again.
    fn insists_on_paying(&self, refusal: &Refusal) -> bool {
        let again = |(at, why): &(usize, String)| *at == self.trace.len() && *why == refusal.to_string();
        matches!(refusal, Refusal::Pay(_)) && self.wanted_to_pay.as_ref().is_some_and(again)
    }

    /// What to tell a model that wants to send this and must not. Ends the run if it is not ours.
    async fn why_not_send(&mut self, screen: &Screen, what: &str) -> Going<Option<String>> {
        // In many apps the enter key does not send. If nothing at all has come of it, the "yes" for it still counts.
        let in_vain = |at: &usize| self.trace.get(*at).is_some_and(Deed::was_in_vain);
        if self.sent.get(what).is_some_and(in_vain) {
            self.sent.remove(what);
            self.granted = Some(what.to_owned());
        }
        if self.sent.contains_key(what) {
            tracing::debug!(reason = "it has been sent in this run already", "not done");
            // One "yes" and one task are good for one message, however sure the model is that it needs another.
            return Ok(Some(format!(
                "{what}: this has been done already in this run, and is not done twice"
            )));
        }
        self.is_ours_to_send(screen).await
    }

    /// Does what the guard has cleared, and writes it down.
    pub async fn perform(&mut self, cleared: &Cleared, screen: &Screen, act: Act, sends: bool) -> Going<Did> {
        self.close_step();
        let number = self.steps.len() as u32 + 1;
        let picture = self.company.before(number);
        let at = self.began.elapsed();
        match self.phone.act(cleared).await {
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
            why: act.why.clone().filter(|why| !why.is_empty()),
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
        self.trace.push(act.into_deed(screen, sends));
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
    pub async fn sending(
        &mut self,
        screen: &Screen,
        gesture: &Gesture,
        words: &str,
    ) -> Going<Option<String>> {
        if !self.guard.is_sending(screen, gesture) {
            return Ok(None);
        }
        // Whom it is for is said by the title or by another field, so the message is what counts.
        let written: Vec<(Field, &Node)> = self
            .guard
            .filled(screen)
            .into_iter()
            .map(|(id, node)| (self.guard.field(screen, id), node))
            .collect();
        let message = [true, false].into_iter().find_map(|is_message| {
            let mut fields = written
                .iter()
                .filter(|(field, _)| (*field != Field::Recipient) == is_message)
                .map(|(_, node)| node);
            let last = fields.clone().next_back();
            fields.find(|node| node.focused).or(last)
        });
        let what =
            message.map_or_else(|| words.to_owned(), |node| format!("Send “{}”", plain(&node.text, 100)));
        self.in_context(screen, &what).await.map(Some)
    }

    /// The same with the app and the title of its page: `Send “Hello” in Chatter (Robin)`.
    pub async fn in_context(&mut self, screen: &Screen, what: &str) -> Going<String> {
        let app = plain(&self.in_front(screen).await?, 40);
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
        let answer = self.company.may(&what).await;
        self.waited_for_owner += since.elapsed();
        match answer {
            Answer::Yes => {
                self.granted = Some(what);
                Ok(())
            }
            Answer::No => Err(Outcome::Declined(format!("You have said no to this: {what}."))),
            Answer::Nobody => Err(Outcome::NeedsYou(format!(
                "I wanted to do this, which the task may not do alone: {what}."
            ))),
        }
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
fn kind(gesture: &Gesture) -> &'static str {
    match gesture {
        Gesture::Open { .. } => "open",
        Gesture::Tap(_) => "tap",
        Gesture::DoubleTap(_) => "double tap",
        Gesture::Hold(_) => "hold",
        Gesture::Swipe { .. } => "swipe",
        Gesture::Scroll { .. } => "scroll",
        Gesture::Write { .. } => "write",
        Gesture::Press(Key::Enter) => "enter",
        Gesture::Press(_) => "key",
    }
}

fn done(deed: &RouteDeed) -> String {
    if let RouteDeed::Write { field, text, .. } = deed
        && text.is_empty()
    {
        return format!("Emptied {}", quoted(field.called()));
    }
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
