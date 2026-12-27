//! Walking a route that is known from an earlier run, without asking anybody.
//!
//! Nothing here waits for a fixed time. The screen is looked at again and again until the thing that the next step
//! needs is there and stands still, or until it is clear that it will not come.

use std::time::Duration;

use tactotum_core::{
    gesture::{Gesture, Key, Target},
    ports::{Message, Part, Question, Speaker},
    route::{Looks, Route, RouteDeed, find, landmarks},
    run::{Outcome, Source},
    screen::{Screen, tree::Tree},
    words::quoted,
};
use tokio::time::Instant;

use crate::{
    flight::{Flight, Going, lost},
    hands::{Act, Did, STARTING},
    obstacles::is_loading,
    reach::{MOST_ASIDE, PATIENCE, PATIENCE_WITH_STRANGERS, Reached, STILL, in_the_way},
    trace::told,
    work::Asked,
};

/// Where a step has led.
enum Taken {
    /// To the next one.
    Next,
    /// It does not fit, for this reason.
    Lost(String),
}

/// How the owner's helper comes back to the route.
enum Helped {
    /// Go on with this step.
    Resume(usize),
    /// The goal is reached.
    Done(String),
}

impl Flight<'_> {
    /// Walks the route. Where it does not fit, the model takes over until it does again.
    pub async fn walk(&mut self, route: &Route) -> Going<Outcome> {
        self.company.busy("Doing it as last time");
        let mut at = 0;
        let mut alone = true;
        while let Some(step) = route.steps.get(at) {
            self.within_limits()?;
            let why = if !self.has_gone().await? {
                "the last message has not been sent: its text still stands in the field".to_owned()
            } else if step.judgement {
                "what is right there depends on what the screen says today".to_owned()
            } else {
                match self.take(route, at).await? {
                    Taken::Next => {
                        at += 1;
                        continue;
                    }
                    Taken::Lost(why) => why,
                }
            };
            // What stands in quotation marks is from the screen, and may be a message to somebody.
            let reason = why.split('“').next().unwrap_or_default();
            tracing::debug!(step = at, reason, "the route does not say how to go on");
            alone = false;
            match self.get_help(route, at, &why).await? {
                Helped::Resume(next) => at = next,
                Helped::Done(say) => return Ok(Outcome::Done(say)),
            }
        }
        self.arrive_at(route, alone).await
    }

    /// Does one step of the route.
    async fn take(&mut self, route: &Route, at: usize) -> Going<Taken> {
        let step = &route.steps[at];
        let (gesture, deed, screen) = match &step.deed {
            RouteDeed::Nothing => return Ok(Taken::Next),
            RouteDeed::Open { package, label } => {
                let screen = self.look().await?;
                let screen = self.without_shade(screen).await?;
                // An older route may not know what people call the app. Asking the phone takes time, so only then.
                let label = if label.is_empty() { self.label(package).await? } else { label.clone() };
                let deed = RouteDeed::Open { package: package.clone(), label };
                (self.opening(package, &screen), deed, screen)
            }
            RouteDeed::Press(key) => {
                let mut screen = self.after_the_last(route).await?;
                if *key == Key::Back {
                    screen = self.without_keyboard(screen).await?;
                }
                (Gesture::Press(*key), step.deed.clone(), screen)
            }
            RouteDeed::Swipe { from, to, millis } => {
                let screen = self.after_the_last(route).await?;
                let gesture = Gesture::Swipe { from: from.on(&screen), to: to.on(&screen), millis: *millis };
                (gesture, step.deed.clone(), screen)
            }
            RouteDeed::Scroll { direction, .. } => return self.scroll_until(route, at, *direction).await,
            RouteDeed::Tap(looks) | RouteDeed::DoubleTap(looks) | RouteDeed::Hold(looks)
                if !looks.seen_as.is_empty() =>
            {
                let screen = self.after_the_last(route).await?;
                let Some(point) = self.point_at(&looks.seen_as, &screen).await? else {
                    return Ok(Taken::Lost(format!("{} cannot be seen", looks.seen_as)));
                };
                let looks = Looks::seen(&looks.seen_as, point, &screen);
                let (gesture, deed) = touch(&step.deed, Target::Point(point), looks);
                (gesture, deed, screen)
            }
            RouteDeed::Tap(looks)
            | RouteDeed::DoubleTap(looks)
            | RouteDeed::Hold(looks)
            | RouteDeed::Write { field: looks, .. } => {
                match self.reach(route, at, looks).await? {
                    Reached::Here(screen, node) => {
                        // What it looks like today will be the better description tomorrow.
                        let mut now = Looks::of(&Tree::new(&screen), node).unwrap_or_else(|| looks.clone());
                        (now.checked, now.selected) = (looks.checked, looks.selected);
                        let (gesture, deed) = touch(&step.deed, Target::Node(node), now);
                        (gesture, deed, screen)
                    }
                    Reached::Already => {
                        self.spared.insert(at);
                        return Ok(Taken::Next);
                    }
                    Reached::Lost(_) if step.now_and_then => {
                        self.spared.insert(at);
                        return Ok(Taken::Next);
                    }
                    Reached::Lost(why) => return Ok(Taken::Lost(why)),
                }
            }
        };
        if self.would_send_unwritten(route, at, &screen, &gesture) {
            return Ok(Taken::Lost("it would send something that has not been written in this run".into()));
        }
        let words = told(&deed);
        match self.act(&screen, route_act(gesture, deed, Some(at))).await? {
            Did::Yes => {
                self.note(&words);
                Ok(Taken::Next)
            }
            // It was there a moment ago. Look again; this ends when the time for the run does, or with help.
            Did::TooLate => {
                self.settle_shortly().await?;
                self.missed += 1;
                if self.missed > 5 {
                    return Ok(Taken::Lost("the screen keeps changing".into()));
                }
                Box::pin(self.take(route, at)).await
            }
            Did::MustNot(why) => Ok(Taken::Lost(why)),
        }
    }

    /// Scrolls until the next thing can be seen, or as often as last time if there is no next thing.
    async fn scroll_until(
        &mut self,
        route: &Route,
        at: usize,
        direction: tactotum_core::gesture::Direction,
    ) -> Going<Taken> {
        let next = route.steps.get(at + 1).and_then(|step| target(&step.deed));
        let mut screen = self.after_the_last(route).await?;
        for _ in 0..12 {
            if next.is_some_and(|looks| find(&Tree::new(&screen), looks).is_some()) {
                break;
            }
            let deed = RouteDeed::Scroll { list: None, direction };
            let gesture = Gesture::Scroll { target: None, direction };
            if self.act(&screen, route_act(gesture, deed, Some(at))).await? == Did::Yes && next.is_none() {
                return Ok(Taken::Next);
            }
            screen = self.arrive().await?;
            self.check(&screen)?;
            if self.trace.last().is_some_and(crate::trace::Deed::was_in_vain) {
                break;
            }
        }
        self.spared.insert(at);
        Ok(Taken::Next)
    }

    /// Lets the model go on until the route fits again.
    async fn get_help(&mut self, route: &Route, at: usize, why: &str) -> Going<Helped> {
        let step = &route.steps[at];
        self.note(&format!(
            "(In an earlier run the next step was this: {}. It cannot simply be repeated: {why}. Decide how to go on)",
            told(&step.deed)
        ));
        loop {
            let before = self.trace.len();
            if let Asked::Done(say) = self.decide(Some(at)).await? {
                return Ok(Helped::Done(say));
            }
            let new = &self.trace[before.min(self.trace.len())..];
            if new.is_empty() {
                continue;
            }
            let has_written = self
                .trace
                .iter()
                .any(|deed| deed.instead_of == Some(at) && matches!(deed.what, RouteDeed::Write { .. }));
            let screen = self.arrive().await?;
            let tree = Tree::new(&screen);
            let fits = |index: usize| {
                route.steps.get(index).is_some_and(|step| {
                    step.package == screen.package
                        && target(&step.deed).is_some_and(|looks| find(&tree, looks).is_some())
                })
            };
            // What the route wanted is there after all.
            if !step.judgement && fits(at) {
                return Ok(Helped::Resume(at));
            }
            // What was to be written has to be written before the next step makes sense.
            let replaced = has_written || !matches!(step.deed, RouteDeed::Write { .. });
            let last = at + 1 == route.steps.len();
            if replaced && (last && step.judgement || fits(at + 1) || landmarks::are_here(&step.then, &tree))
            {
                return Ok(Helped::Resume(at + 1));
            }
        }
    }

    /// All steps are done. Does the screen show what it should?
    async fn arrive_at(&mut self, route: &Route, alone: bool) -> Going<Outcome> {
        if !self.has_gone().await? {
            let screen = self.look().await?;
            if !self.repeat_the_last(route, &screen).await? || !self.has_gone().await? {
                if self.models.decide.is_none() {
                    return Err(Outcome::Failed(
                        "The message has not been sent. The app did not take it.".into(),
                    ));
                }
                return self.work_it_out().await;
            }
        }
        let mut since = Instant::now();
        let (mut twice, mut aside, mut repeated) = (false, 0, false);
        loop {
            let screen = self.look().await?;
            self.check(&screen)?;
            let tree = Tree::new(&screen);
            let waited = since.elapsed();
            let followed = self.has_followed(route, &tree, waited);
            let there = followed && landmarks::are_here(&route.arrival, &tree);
            if there && twice {
                self.landed(&screen);
                if let Some(say) = &route.says {
                    self.walked_alone = alone;
                    return Ok(Outcome::Done(say.clone()));
                }
                break;
            }
            if followed
                && !there
                && waited >= Duration::from_millis(400)
                && aside < MOST_ASIDE
                && let Some(node) = in_the_way(route, &tree)
            {
                aside += 1;
                self.put_aside(&screen, node).await?;
                since = Instant::now();
                continue;
            }
            let patience = if screen.blank {
                STARTING
            } else if is_loading(&screen) || self.is_strange(route, &tree) {
                PATIENCE_WITH_STRANGERS
            } else if self.trace.last().is_some_and(|deed| deed.is_pending(&screen)) {
                PATIENCE
            } else {
                STILL * 2
            };
            if !there && waited >= patience {
                // The last tap may have got lost, like any other.
                if !std::mem::replace(&mut repeated, true) && self.repeat_the_last(route, &screen).await? {
                    since = Instant::now();
                    continue;
                }
                if self.models.decide.is_none() {
                    return Err(Outcome::Failed(
                        "I have done everything as last time, but the screen does not look as it did then."
                            .into(),
                    ));
                }
                break;
            }
            twice = there;
            self.settle_shortly().await?;
        }
        self.note("(Everything that was done in an earlier run has been done. If the task is done, say so. If not, go on)");
        self.work_it_out().await
    }

    /// Asks a model that can see where something is.
    async fn point_at(&mut self, what: &str, screen: &Screen) -> Going<Option<tactotum_core::screen::Point>> {
        let models = [&self.models.see, &self.models.decide, &self.models.think];
        let Some(model) = models.into_iter().flatten().find(|model| model.abilities().sees).cloned() else {
            return Ok(None);
        };
        let abilities = model.abilities();
        let picture =
            self.phone.picture(abilities.longest_side(screen.size)).await.map_err(|error| lost(&error))?;
        let question = Question {
            instructions: "You are shown the screen of a phone. Say where the middle of a thing is.".into(),
            messages: vec![Message {
                speaker: Speaker::User,
                parts: vec![
                    Part::Picture(picture.clone()),
                    Part::Text(where_is(what, abilities.places, &picture)),
                ],
            }],
            schema: serde_json::json!({
                "type": "object",
                "properties": { "there": { "type": "boolean" }, "x": { "type": "integer" }, "y": { "type": "integer" } },
                "required": ["there", "x", "y"],
                "additionalProperties": false,
            }),
            longest_answer: 60,
        };
        let answer = self.ask(&model, &question, "Looking at the screen").await?;
        let place = answer["there"]
            .as_bool()
            .filter(|there| *there)
            .and(answer["x"].as_f64().zip(answer["y"].as_f64()));
        Ok(place.map(|(x, y)| abilities.places.on_screen(x, y, picture.size, screen.size)))
    }
}

fn where_is(
    what: &str,
    places: tactotum_core::ports::Places,
    picture: &tactotum_core::screen::Picture,
) -> String {
    let unit = match places {
        tactotum_core::ports::Places::Thousandths => {
            "in thousandths of the width and the height, from the upper left corner".to_owned()
        }
        tactotum_core::ports::Places::Pixels => {
            format!(
                "in pixels of the picture, which is {} wide and {} high",
                picture.size.width, picture.size.height
            )
        }
    };
    format!(
        "Where is this: {}? Answer with x and y {unit}. If it is not there, \"there\" is false.",
        quoted(what)
    )
}

/// The thing that a step touches.
pub const fn target(deed: &RouteDeed) -> Option<&Looks> {
    match deed {
        RouteDeed::Tap(looks) | RouteDeed::DoubleTap(looks) | RouteDeed::Hold(looks) => Some(looks),
        RouteDeed::Write { field, .. } => Some(field),
        _ => None,
    }
}

/// The same deed for the thing as it is today.
fn touch(deed: &RouteDeed, target: Target, looks: Looks) -> (Gesture, RouteDeed) {
    match deed {
        RouteDeed::DoubleTap(_) => (Gesture::DoubleTap(target), RouteDeed::DoubleTap(looks)),
        RouteDeed::Hold(_) => (Gesture::Hold(target), RouteDeed::Hold(looks)),
        RouteDeed::Write { text, replace, .. } => (
            Gesture::Write { target: Some(target), text: text.clone(), replace: *replace },
            RouteDeed::Write { field: looks, text: text.clone(), replace: *replace },
        ),
        _ => (Gesture::Tap(target), RouteDeed::Tap(looks)),
    }
}

pub const fn route_act(gesture: Gesture, deed: RouteDeed, known: Option<usize>) -> Act {
    Act {
        gesture,
        deed,
        why: None,
        source: Source::Route,
        decided: Duration::ZERO,
        known,
        instead_of: None,
        aside: false,
    }
}
