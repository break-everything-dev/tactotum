//! Carrying out what a model has decided, one gesture after the other, for as long as nothing unexpected happens.

use std::time::Duration;

use tactotum_core::{
    gesture::{Gesture, Key, Target},
    ports::Places,
    route::{Looks, RouteDeed, find, landmarks},
    run::{Outcome, Source},
    screen::{NodeId, Screen, Size, tree::Tree},
    text::plain,
    words::{comparable, quoted},
};
use tokio::time::Instant;

use crate::{
    flight::{Flight, Going, lost},
    hands::{Act, Did},
    trace::told,
    view::View,
    walk::target,
    wishes::{Decision, Wish},
    work::{Asked, sentence},
};

/// How long to look for something that a planned gesture needs.
const PATIENCE: Duration = Duration::from_millis(1_500);

/// A decision, and what it was made from.
pub struct Decided {
    pub screen: Screen,
    pub view: View,
    pub decision: Decision,
    /// How long it took.
    pub took: Duration,
    /// The step of the known route in whose place it was made.
    pub instead_of: Option<usize>,
    /// How large the picture was that the model has seen, and how it says where something is.
    pub picture: Option<(Size, Places)>,
}

/// What a wish comes down to.
enum Meant {
    /// These gestures.
    Gestures(Vec<(Gesture, RouteDeed)>),
    /// The goal is reached.
    Done(String),
    /// Nothing to touch. Look again.
    Nothing,
}

impl Flight<'_> {
    /// Does what was decided.
    pub async fn carry_out(&mut self, decided: Decided) -> Going<Asked> {
        let Decided { mut screen, view, decision, took, instead_of, picture } = decided;
        if decision.wishes.is_empty() {
            self.note("You have not named anything to do. Name at least one thing");
            return Ok(Asked::Going);
        }
        let print = landmarks::fingerprint(&screen);
        // Numbers are only good for the screen that the model has seen, so every thing is described first.
        let planned: Vec<(Wish, Option<NodeId>, Option<Looks>)> = {
            let tree = Tree::new(&screen);
            let plan = decision.wishes.into_iter().map(|wish| {
                let node = number_of(&wish).and_then(|on| view.thing_at(on));
                let looks = node.and_then(|id| Looks::of(&tree, id));
                (wish, node, looks)
            });
            plan.collect()
        };
        for (index, (wish, mut node, looks)) in planned.into_iter().enumerate() {
            if let Some(on) = number_of(&wish).filter(|_| looks.is_none()) {
                self.note(&format!("There was no [{on}] on the screen. Only use numbers that are there"));
                break;
            }
            if index > 0 {
                self.settle_shortly().await?;
                match &looks {
                    Some(looks) => match self.wait_for(looks).await? {
                        Some((now, found)) => (screen, node) = (now, Some(found)),
                        None => break,
                    },
                    None => screen = self.look().await?,
                }
            }
            if index == 0 && self.has_second_thoughts(&wish, node, &screen, print) {
                return Ok(Asked::Going);
            }
            let gestures = match self.what_is_meant(wish, node.zip(looks), &screen, picture).await? {
                Meant::Gestures(gestures) => gestures,
                Meant::Done(say) => match self.accept_done(&say, &screen) {
                    Some(asked) => return Ok(asked),
                    None => break,
                },
                Meant::Nothing => break,
            };
            for (position, (gesture, deed)) in gestures.into_iter().enumerate() {
                let words = told(&deed);
                let first = index == 0 && position == 0;
                if first && self.circles.trying(print, &words) >= 2 {
                    self.note(&format!(
                        "{words}: tried here twice already, and it did not help. Try something else"
                    ));
                    return Ok(Asked::Going);
                }
                if position > 0 {
                    self.settle_shortly().await?;
                    screen = self.look().await?;
                }
                let act = Act {
                    gesture,
                    deed,
                    why: first.then(|| plain(&decision.why, 120)),
                    source: Source::Model,
                    decided: if first { took } else { Duration::ZERO },
                    known: None,
                    instead_of,
                    aside: false,
                };
                match self.act(&screen, act).await? {
                    Did::Yes => self.note(&words),
                    Did::TooLate => {
                        self.note(&format!(
                            "{words}: the screen changed before that, so nothing was touched"
                        ));
                        return Ok(Asked::Going);
                    }
                    Did::MustNot(why) => {
                        self.note(&why);
                        return Ok(Asked::Going);
                    }
                }
            }
        }
        Ok(Asked::Going)
    }

    /// What small models do although it leads nowhere: they leave the page that they have just reached, and switch off
    /// what they have just switched on. They are told so once. Whoever insists has a reason.
    fn has_second_thoughts(
        &mut self,
        wish: &Wish,
        node: Option<NodeId>,
        screen: &Screen,
        print: u64,
    ) -> bool {
        let Some(last) = self.trace.last().filter(|deed| !deed.was_in_vain() && !deed.aside) else {
            return false;
        };
        let leaves = matches!(wish, Wish::Press(Key::Back | Key::Home));
        if leaves && matches!(last.what, RouteDeed::Tap(_) | RouteDeed::Open { .. }) {
            // The first time in a run, and whenever this page has been left like that before.
            let insists = self.asked_to_stay == Some(self.trace.len());
            if !insists && (self.asked_to_stay.is_none() || self.left.contains(&print)) {
                self.asked_to_stay = Some(self.trace.len());
                self.note(
                    "You wanted to leave this page, which the last step has brought up. That was not done. If the task is \
                     done, answer \"done\". If not, look for the next step on this page",
                );
                return true;
            }
            self.left.insert(print);
        }
        if let (Wish::Tap(_), Some(node)) = (wish, node.and_then(|id| screen.node(id)))
            && node.checkable
        {
            let tree = Tree::new(screen);
            let is_it = |looks: &Looks| {
                find(&tree, looks).and_then(|found| tree.node(found.node)).is_some_and(|found| found == node)
            };
            let own = self.trace.iter().rev().find(|deed| {
                deed.known.is_none() && target(&deed.what).is_some_and(is_it) && deed.new_state().is_some()
            });
            if own.and_then(crate::trace::Deed::new_state) == Some(node.checked)
                && self.circles.trying(print, "undo") == 0
            {
                let state = if node.checked { "ON" } else { "OFF" };
                self.note(&format!(
                    "You wanted to touch a switch again that is {state} because of you. That would undo it, so it was not \
                     done. If everything is as the task wants it, answer \"done\". If not, do what is still missing"
                ));
                return true;
            }
        }
        false
    }

    async fn what_is_meant(
        &mut self,
        wish: Wish,
        thing: Option<(NodeId, Looks)>,
        screen: &Screen,
        picture: Option<(Size, Places)>,
    ) -> Going<Meant> {
        let touch = |with: fn(Target) -> Gesture, deed: fn(Looks) -> RouteDeed| {
            thing.clone().map_or(Meant::Nothing, |(id, looks)| {
                Meant::Gestures(vec![(with(Target::Node(id)), deed(looks))])
            })
        };
        Ok(match wish {
            Wish::Tap(_) => touch(Gesture::Tap, RouteDeed::Tap),
            Wish::DoubleTap(_) => touch(Gesture::DoubleTap, RouteDeed::DoubleTap),
            Wish::Hold(_) => touch(Gesture::Hold, RouteDeed::Hold),
            Wish::TapAt { x, y, what } => {
                let Some((size, places)) = picture else { return Ok(Meant::Nothing) };
                let point = places.on_screen(x, y, size, screen.size);
                let tree = Tree::new(screen);
                // If the list knows what is there, that is the better way to say it.
                let speaks = |id: &NodeId| screen.node(*id).is_some_and(|node| !node.says().is_empty());
                let looks = tree.at(point).filter(speaks).and_then(|id| Looks::of(&tree, id));
                let looks = looks.unwrap_or_else(|| Looks::seen(&plain(&what, 80), point, screen));
                Meant::Gestures(vec![(Gesture::Tap(Target::Point(point)), RouteDeed::Tap(looks))])
            }
            Wish::Write { text, enter, .. } => {
                let Some((id, field)) = thing else { return Ok(Meant::Nothing) };
                if !screen.node(id).is_some_and(|node| node.editable) {
                    // Often this is what the field hides behind: a search that opens, or the person to be written to.
                    self.note("That is no field to write into, so it was only tapped. Write as soon as there is a field");
                    return Ok(Meant::Gestures(vec![(
                        Gesture::Tap(Target::Node(id)),
                        RouteDeed::Tap(field),
                    )]));
                }
                let gesture =
                    Gesture::Write { target: Some(Target::Node(id)), text: text.clone(), replace: true };
                let mut gestures = vec![(gesture, RouteDeed::Write { field, text, replace: true })];
                if enter {
                    gestures.push((Gesture::Press(Key::Enter), RouteDeed::Press(Key::Enter)));
                }
                Meant::Gestures(gestures)
            }
            Wish::Scroll(direction) => {
                let deed = RouteDeed::Scroll { list: None, direction };
                Meant::Gestures(vec![(Gesture::Scroll { target: None, direction }, deed)])
            }
            Wish::Press(key) => Meant::Gestures(vec![(Gesture::Press(key), RouteDeed::Press(key))]),
            Wish::Open(name) => match self.app_called(&name).await? {
                Some((package, label)) => {
                    let gesture = Gesture::Open { package: package.clone() };
                    Meant::Gestures(vec![(gesture, RouteDeed::Open { package, label })])
                }
                None => Meant::Nothing,
            },
            Wish::Wait => {
                self.company.busy("Waiting for the app");
                let quiet = Duration::from_millis(1_500);
                self.phone.settle(quiet, Duration::from_secs(4)).await.map_err(|error| lost(&error))?;
                self.note("Waited");
                Meant::Nothing
            }
            Wish::Search(words) => {
                self.search(&words).await;
                Meant::Nothing
            }
            Wish::Look => Meant::Nothing,
            Wish::Done(say) => Meant::Done(say),
            Wish::GiveUp(say) => return Err(Outcome::Failed(sentence(&say, "It cannot be done."))),
            Wish::AskOwner(say) => return Err(Outcome::NeedsYou(sentence(&say, "Only you can go on here."))),
        })
    }

    /// The app that people call so. Tells the model what there is if there is none.
    async fn app_called(&mut self, name: &str) -> Going<Option<(String, String)>> {
        let apps = self.apps().await?;
        let wanted = comparable(name);
        let same = apps.iter().find(|app| comparable(&app.label) == wanted || app.package == name.trim());
        let close = || {
            let mut close = apps.iter().filter(|app| {
                let label = comparable(&app.label);
                !label.is_empty()
                    && !wanted.is_empty()
                    && (label.contains(&wanted) || wanted.contains(&label))
            });
            // Two that fit equally well are none.
            close.next().filter(|_| close.next().is_none())
        };
        if let Some(app) = same.or_else(close) {
            return Ok(Some((app.package.clone(), app.label.clone())));
        }
        if let Some(app) = self.guard.app_called(name) {
            let (label, why) = (plain(&app.label, 40), &app.why);
            return Err(Outcome::Money(format!("{label} is out of bounds: {why}. I do not open it.")));
        }
        let mut labels: Vec<String> = apps.iter().map(|app| crate::view::data(&app.label, 40)).collect();
        labels.sort();
        labels.truncate(80);
        self.note(&format!(
            "There is no app called {} that may be opened. There are: {}",
            quoted(name),
            labels.join(", ")
        ));
        Ok(None)
    }

    /// Waits until a thing can be seen, but not for long.
    pub async fn wait_for(&mut self, looks: &Looks) -> Going<Option<(Screen, NodeId)>> {
        let since = Instant::now();
        loop {
            let screen = self.look().await?;
            if let Some(found) = find(&Tree::new(&screen), looks) {
                return Ok(Some((screen, found.node)));
            }
            if since.elapsed() >= PATIENCE {
                return Ok(None);
            }
            self.settle_shortly().await?;
        }
    }

    /// Between two gestures that belong together.
    pub async fn settle_shortly(&mut self) -> Going<()> {
        let quiet = Duration::from_millis(60);
        self.phone.settle(quiet, Duration::from_millis(200)).await.map(|_| ()).map_err(|error| lost(&error))
    }
}

const fn number_of(wish: &Wish) -> Option<i64> {
    match wish {
        Wish::Tap(on) | Wish::DoubleTap(on) | Wish::Hold(on) | Wish::Write { on, .. } => Some(*on),
        _ => None,
    }
}
