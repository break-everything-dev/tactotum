//! Waiting for the right moment on a known route: until the last step has shown its effect, and the thing that the next
//! one needs is there and stands still.

use std::time::Duration;

use tactotum_core::{
    gesture::{Gesture, Key, Target},
    route::{Looks, Route, RouteDeed, find, landmarks},
    screen::{NodeId, Screen, tree::Tree},
};
use tokio::time::Instant;

use crate::{
    flight::{Flight, Going, lost},
    hands::{Act, Did, STARTING},
    obstacles::{is_loading, way_past},
    opening::has_opened,
    trace::{Deed, told},
    walk::{route_act, target},
};

/// If nothing has moved for so long, nothing will come any more.
pub const STILL: Duration = Duration::from_millis(1_200);
/// The longest that a thing may take to appear if nothing says that it is loading.
pub const PATIENCE: Duration = Duration::from_secs(5);
/// The same if there is something that nobody has seen before and that offers next to nothing to do. An advertisement
/// shows its cross after some seconds.
pub const PATIENCE_WITH_STRANGERS: Duration = Duration::from_secs(8);
/// The same if something does.
pub const PATIENCE_WHILE_LOADING: Duration = Duration::from_secs(15);
/// So many things in a row are put aside. More would be a circle.
pub const MOST_ASIDE: u32 = 4;

/// So many steps back may lead to the front door of an app. After that it is opened there.
const MOST_BACKS: u32 = 3;

/// What came of looking for the thing that a step needs.
pub enum Reached {
    Here(Screen, NodeId),
    /// The step does not have to be done today: the switch is on already, the page is open already.
    Already,
    Lost(String),
}

/// What has been tried to bring up a thing that did not come.
#[derive(Debug, Default)]
struct Tries {
    /// The keyboard was closed.
    uncovered: bool,
    /// The last tap was done once more.
    repeated: bool,
    /// So many steps back towards the front door of the app.
    backs: u32,
    /// The app was opened at its front door.
    anew: bool,
}

impl Flight<'_> {
    /// Waits for the thing that a step needs.
    pub async fn reach(&mut self, route: &Route, at: usize, looks: &Looks) -> Going<Reached> {
        let step = &route.steps[at];
        let toggles = self.job.instructions.to_lowercase().contains("toggle");
        let mut since = Instant::now();
        let (mut still_since, mut still) = (since, None);
        let mut seen = None;
        let mut aside = 0;
        let mut tries = Tries::default();
        loop {
            self.within_limits()?;
            let screen = self.look().await?;
            self.check(&screen)?;
            let tree = Tree::new(&screen);
            let waited = since.elapsed();
            let followed = self.has_followed(route, &tree, waited);
            if followed {
                if let Some(found) = find(&tree, looks) {
                    let place =
                        tree.node(found.node).map(|node| (node.bounds, node.checked, screen.generation));
                    // Twice in the same place: it has stopped sliding in.
                    if seen == place {
                        self.landed(&screen);
                        let now =
                            tree.node(found.node).filter(|node| node.checkable).map(|node| node.checked);
                        if looks.checked.is_some() && now.is_some() && now != looks.checked && !toggles {
                            return Ok(Reached::Already);
                        }
                        if is_open_already(route, at, looks, &tree, found.node) {
                            return Ok(Reached::Already);
                        }
                        return Ok(Reached::Here(screen.clone(), found.node));
                    }
                    seen = place;
                    self.phone
                        .settle(Duration::from_millis(20), Duration::from_millis(60))
                        .await
                        .map_err(|error| lost(&error))?;
                    continue;
                }
                let is_write = matches!(step.deed, RouteDeed::Write { .. });
                if !is_write && landmarks::are_here(&step.then, &tree) {
                    self.landed(&screen);
                    return Ok(Reached::Already);
                }
                if step.now_and_then && waited >= Duration::from_millis(400) {
                    return Ok(Reached::Lost(String::new()));
                }
            }
            seen = None;
            let print = landmarks::fingerprint(&screen);
            if still != Some(print) {
                (still, still_since) = (Some(print), Instant::now());
            }
            let starting = self.is_starting(&screen, waited).await?;
            let loading = is_loading(&screen);
            let over = if starting {
                false
            } else if loading {
                waited >= PATIENCE_WHILE_LOADING
            } else if followed && self.is_strange(route, &tree) {
                waited >= PATIENCE_WITH_STRANGERS
            } else {
                followed && still_since.elapsed() >= STILL || waited >= PATIENCE
            };
            if !loading
                && !starting
                && still_since.elapsed() >= Duration::from_millis(250)
                && aside < MOST_ASIDE
                && let Some(node) = in_the_way(route, &tree)
            {
                aside += 1;
                self.put_aside(&screen, node).await?;
                since = Instant::now();
                still = None;
                continue;
            }
            if over {
                if self.try_something(route, at, &screen, &mut tries).await? {
                    since = Instant::now();
                    still = None;
                    continue;
                }
                self.landed(&screen);
                return Ok(Reached::Lost("what it needs is not on the screen".into()));
            }
            self.phone
                .settle(Duration::from_millis(40), Duration::from_millis(150))
                .await
                .map_err(|error| lost(&error))?;
        }
    }

    /// The thing has not come. Does what may bring it up, each once, and says whether there was anything left to try.
    async fn try_something(
        &mut self,
        route: &Route,
        at: usize,
        screen: &Screen,
        tries: &mut Tries,
    ) -> Going<bool> {
        // What the step needs may lie under the keyboard.
        if screen.keyboard && !tries.uncovered {
            tries.uncovered = true;
            self.landed(screen);
            self.without_keyboard(screen.clone()).await?;
            return Ok(true);
        }
        if !tries.repeated && self.repeat_the_last(route, screen).await? {
            tries.repeated = true;
            return Ok(true);
        }
        // The route begins at the front door of the app, which was opened where it was left.
        let Some(RouteDeed::Open { package, .. }) = at.checked_sub(1).map(|last| &route.steps[last].deed)
        else {
            return Ok(false);
        };
        let at_the_front = tries.anew
            || self.began_afresh(package)
            || landmarks::are_here(&route.steps[at - 1].then, &Tree::new(screen));
        if at_the_front {
            return Ok(false);
        }
        if tries.backs < MOST_BACKS
            && let Some(at_the_front) = self.go_back(screen, package).await?
        {
            // Some apps do not care about that key.
            let in_vain = self.trace.last().is_some_and(Deed::was_in_vain);
            tries.backs = if in_vain { MOST_BACKS } else { tries.backs + 1 };
            tries.anew = at_the_front;
            return Ok(true);
        }
        tries.anew = true;
        self.begin_anew(screen, package).await
    }

    /// The screen shows what the last step was for, or at least something else than before.
    pub fn has_followed(&self, route: &Route, tree: &Tree<'_>, waited: Duration) -> bool {
        let Some(last) = self.trace.last().filter(|deed| deed.after.is_none()) else { return true };
        if let RouteDeed::Open { package, .. } = &last.what {
            return has_opened(last, package, tree.screen(), waited);
        }
        if let RouteDeed::Write { text, .. } = &last.what
            && tree.screen().nodes.iter().any(|node| node.editable && node.text.trim() == text.trim())
        {
            // The same words may have been there already, left over from another day.
            return true;
        }
        if last.was_painted() {
            return waited >= Duration::from_millis(400);
        }
        let changed = landmarks::fingerprint(tree.screen()) != landmarks::fingerprint(&last.before);
        let then = last.known.and_then(|known| route.steps.get(known)).map(|step| step.then.as_slice());
        match then {
            Some(then) if !then.is_empty() => {
                let is_there = landmarks::are_here(then, tree);
                // What it leads to may have been there before, and then there is nothing to wait for. How a switch
                // stands can be seen, so there it would be a tap that got lost.
                let is_switch = target(&last.what).is_none_or(|looks| looks.checked.is_some());
                let was_there = !changed && is_there && !is_switch && waited >= STILL * 2;
                // It may not look the way that it did, but it does not look as it did before either.
                changed && (is_there || waited >= Duration::from_millis(500)) || was_there
            }
            _ => changed || waited >= STILL,
        }
    }

    /// This is not where the last step should have led, and there is hardly anything to do here.
    pub fn is_strange(&self, route: &Route, tree: &Tree<'_>) -> bool {
        let step = self.trace.last().and_then(|deed| deed.known).and_then(|known| route.steps.get(known));
        let elsewhere =
            step.is_some_and(|step| !step.then.is_empty() && !landmarks::are_here(&step.then, tree));
        elsewhere && tree.screen().nodes.iter().filter(|node| node.touchable()).count() <= 3
    }

    /// The last step is over; this is what it has led to.
    pub fn landed(&mut self, screen: &Screen) {
        self.close_step();
        if let Some(deed) = self.trace.last_mut().filter(|deed| deed.after.is_none()) {
            deed.after = Some(screen.clone());
        }
    }

    /// The screen once the last step has shown its effect, for a step that needs nothing on it.
    pub async fn after_the_last(&mut self, route: &Route) -> Going<Screen> {
        let since = Instant::now();
        loop {
            let screen = self.look().await?;
            self.check(&screen)?;
            let patience = if screen.blank { STARTING } else { PATIENCE };
            if self.has_followed(route, &Tree::new(&screen), since.elapsed())
                && !is_loading(&screen)
                && !screen.blank
                || since.elapsed() >= patience
            {
                self.landed(&screen);
                return Ok(screen);
            }
            self.settle_shortly().await?;
        }
    }

    /// Closes something that lies over the app.
    pub async fn put_aside(&mut self, screen: &Screen, node: NodeId) -> Going<()> {
        let Some(looks) = Looks::of(&Tree::new(screen), node) else { return Ok(()) };
        self.landed(screen);
        let deed = RouteDeed::Tap(looks);
        let words = told(&deed);
        let act = Act { aside: true, ..route_act(Gesture::Tap(Target::Node(node)), deed, None) };
        if self.act(screen, act).await? == Did::Yes {
            self.note(&format!("{words}, because something was in the way"));
        }
        Ok(())
    }

    /// With the keyboard open, "back" only closes that. Whether it is open can be different every day, so it is no part of
    /// a route.
    pub async fn without_keyboard(&mut self, screen: Screen) -> Going<Screen> {
        if !screen.keyboard {
            return Ok(screen);
        }
        let act =
            Act { aside: true, ..route_act(Gesture::Press(Key::Back), RouteDeed::Press(Key::Back), None) };
        if self.act(&screen, act).await? != Did::Yes {
            return Ok(screen);
        }
        let since = Instant::now();
        loop {
            let now = self.look().await?;
            if !now.keyboard || since.elapsed() >= STILL {
                self.landed(&now);
                return Ok(now);
            }
            self.settle_shortly().await?;
        }
    }

    /// A tap can get lost while an app is busy. If the last one has changed nothing at all, it is done once more.
    pub async fn repeat_the_last(&mut self, route: &Route, screen: &Screen) -> Going<bool> {
        let Some(last) = self.trace.last() else { return Ok(false) };
        // If nothing could be seen of it last time either, it was not lost, and doing it twice would be wrong.
        let silent =
            last.known.and_then(|known| route.steps.get(known)).is_some_and(|step| step.then.is_empty());
        // A message is another matter: that it has not gone can be read in its field.
        let silent = silent && !last.stuck;
        let in_vain = landmarks::fingerprint(screen) == landmarks::fingerprint(&last.before);
        let RouteDeed::Tap(looks) = &last.what else { return Ok(false) };
        if !in_vain || silent || last.aside || !looks.seen_as.is_empty() {
            return Ok(false);
        }
        let Some(found) = find(&Tree::new(screen), looks) else { return Ok(false) };
        let (deed, known) = (last.what.clone(), last.known);
        self.trace.pop();
        let done = self.act(screen, route_act(Gesture::Tap(Target::Node(found.node)), deed, known)).await?;
        Ok(done == Did::Yes)
    }
}

/// The step opens a tab, and it is open today: apps come back with the one that was open last. If the page behind it is
/// another one than it was, the tab may still lead back to its first page, so it is touched then.
fn is_open_already(route: &Route, at: usize, looks: &Looks, tree: &Tree<'_>, node: NodeId) -> bool {
    let step = &route.steps[at];
    let is_open = tree.node(node).is_some_and(|node| node.selected && !node.checkable);
    if !is_open || looks.selected || !matches!(step.deed, RouteDeed::Tap(_)) {
        return false;
    }
    let next = route.steps.get(at + 1).and_then(|next| target(&next.deed));
    // A title may say the same as the line that led there, but it cannot be touched.
    let next_is_here = || {
        next.and_then(|looks| find(tree, looks))
            .is_some_and(|found| tree.node(found.node).is_some_and(|node| node.touchable() || node.editable))
    };
    landmarks::are_here(&step.then, tree) || next_is_here()
}

/// What is known from earlier runs to come now and then, or what looks as if it could be closed.
pub fn in_the_way(route: &Route, tree: &Tree<'_>) -> Option<NodeId> {
    let known = route.steps.iter().filter(|step| step.now_and_then).filter_map(|step| target(&step.deed));
    known.into_iter().find_map(|looks| find(tree, looks)).map(|found| found.node).or_else(|| way_past(tree))
}
