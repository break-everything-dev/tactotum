//! Making a route of what was done, or mending the one that was walked.

use std::collections::BTreeSet;

use tactotum_core::{
    gesture::Key,
    phone::App,
    route::{Route, RouteDeed, RouteStep, VERSION, landmarks},
    run::Outcome,
    screen::{Screen, tree::Tree},
    words::comparable,
};

use crate::{
    asking::lasting, doubts::words, flight::Flight, job::RouteNews, obstacles::way_past, trace::Deed,
    walk::target,
};

/// After so many failures in a row a route is forgotten.
const PATIENCE: u32 = 3;
/// A step that somebody else had to find so often in a row is decided anew each time.
const MISSES: u32 = 2;

/// What was done, and what is known about it.
pub struct Walked<'a> {
    pub trace: &'a [Deed],
    pub instructions: &'a str,
    /// The route that was known before.
    pub old: Option<&'a Route>,
    /// Steps of it that did not have to be done today.
    pub spared: &'a BTreeSet<usize>,
    /// Steps that have to be decided anew each time, in words.
    pub anew: &'a BTreeSet<String>,
    /// Nobody had to help.
    pub alone: bool,
    /// What is installed, with the names that people know.
    pub apps: &'a [App],
}

/// What to do with the route after a run.
pub fn news(flight: &Flight<'_>, outcome: &Outcome) -> RouteNews {
    let old = flight.job.route.as_ref();
    match outcome {
        Outcome::Done(say) => {
            let walked = Walked {
                trace: &flight.trace,
                instructions: &flight.job.instructions,
                old,
                spared: &flight.spared,
                anew: &flight.anew,
                alone: flight.walked_alone,
                apps: flight.apps.as_deref().unwrap_or_default(),
            };
            let Some(mut route) = learn(&walked, say) else {
                // The old one would do the same.
                let is_unsafe = old.is_some() && sends_unwritten(&flight.trace);
                return if is_unsafe { RouteNews::Forget } else { RouteNews::Same };
            };
            route.walked = old.map_or(0, |old| old.walked) + u32::from(flight.walked_alone);
            RouteNews::Keep(route)
        }
        // Such a route would say so again.
        Outcome::Failed(_) if flight.is_false && old.is_some() => RouteNews::Forget,
        Outcome::Failed(_) => match old {
            Some(old) if old.failed + 1 >= PATIENCE => RouteNews::Forget,
            Some(old) => RouteNews::Keep(Route { failed: old.failed + 1, ..old.clone() }),
            None => RouteNews::Same,
        },
        // Neither money nor the owner's finger says anything about the route.
        _ => RouteNews::Same,
    }
}

/// Something was sent that this run has not written. Whoever walks such a route sends whatever stands in the field that
/// day. "Reply" also counts as sending, but there the writing comes afterwards.
pub fn sends_unwritten(trace: &[Deed]) -> bool {
    let writes = |deed: &Deed| matches!(&deed.what, RouteDeed::Write { text, .. } if !text.is_empty());
    trace.iter().rposition(|deed| deed.sends).is_some_and(|last| !trace[..last].iter().any(writes))
        && !trace.iter().rev().take_while(|deed| !deed.sends).any(writes)
}

/// Makes a route. `None` if nothing was done that is worth it, or if it could not be done again without danger.
pub fn learn(walked: &Walked<'_>, say: &str) -> Option<Route> {
    if sends_unwritten(walked.trace) {
        return None;
    }
    let deeds = without_detours(walked.trace, walked.instructions);
    let last = deeds.last()?.after.as_ref()?;
    let mut steps: Vec<RouteStep> = Vec::new();
    let mut next_known = 0;
    let old_steps = walked.old.map_or(&[][..], |old| old.steps.as_slice());
    // Steps of the old route that did not have to be done today are kept for the days on which they do.
    let spared = |steps: &mut Vec<RouteStep>, range: std::ops::Range<usize>| {
        let kept =
            range.filter(|index| walked.spared.contains(index)).filter_map(|index| old_steps.get(index));
        steps.extend(kept.cloned());
    };
    for deed in &deeds {
        if let Some(known) = deed.known.filter(|known| *known >= next_known) {
            spared(&mut steps, next_known..known);
            next_known = known + 1;
        }
        let step = step(deed, old_steps, walked.anew);
        // Several scrolls in a row are one: it goes on until the next thing can be seen.
        let scrolls = matches!(step.deed, RouteDeed::Scroll { .. });
        if !(scrolls && steps.last().is_some_and(|last| last.deed == step.deed)) {
            steps.push(step);
        }
    }
    spared(&mut steps, next_known..old_steps.len());
    begin_with_an_app(&mut steps, &deeds, walked.apps);
    if steps.is_empty() {
        return None;
    }
    let first = deeds.first().map(|deed| &deed.before);
    let (mut arrival, mut says) =
        (landmarks::news(first, &Tree::new(last)), lasting(say, walked.instructions));
    if let Some(old) = walked.old.filter(|_| walked.alone) {
        // What was a sign yesterday and is one today is a good one.
        arrival.clone_from(&old.arrival);
        says.clone_from(&old.says);
    }
    let instructions = walked.instructions.to_owned();
    Some(Route { version: VERSION, instructions, steps, arrival, says, walked: 0, failed: 0 })
}

/// Leaves out what was in vain, what was done on the side, and ways that led back to where they began.
pub fn without_detours<'a>(trace: &'a [Deed], instructions: &str) -> Vec<&'a Deed> {
    let mut kept: Vec<&Deed> = Vec::new();
    let wanted: BTreeSet<String> = words(instructions).collect();
    // Some things happen without a word: "Add to basket" may change nothing that can be seen. If the task speaks of it,
    // leaving it out would be worse than doing it for nothing.
    let speaks_of_it = |deed: &Deed, kept: &[&Deed]| {
        matches!(deed.what, RouteDeed::Tap(_))
            && target(&deed.what)
                .is_some_and(|looks| words(looks.called()).any(|word| wanted.contains(&word)))
            && !kept.iter().any(|earlier| earlier.what.in_words() == deed.what.in_words())
    };
    for deed in trace.iter().filter(|deed| !deed.aside) {
        let open = matches!(deed.what, RouteDeed::Open { .. });
        // Most keys do things that cannot be seen on the screen. "Enter" and "back" do not.
        let unseen = matches!(deed.what, RouteDeed::Press(key) if !matches!(key, Key::Enter | Key::Back));
        // The same words may have been there already, but they will not be there every day.
        let text = |deed: &Deed| match &deed.what {
            RouteDeed::Write { text, .. } => Some(text.clone()),
            _ => None,
        };
        let writes = text(deed).is_some() && kept.last().is_none_or(|earlier| text(earlier) != text(deed));
        if deed.was_in_vain() && !open && !unseen && !writes && !speaks_of_it(deed, &kept) {
            continue;
        }
        // "Back" that leads to a screen on which something else was tried before: that something was a mistake. So it was
        // if the app had to be opened once more to get there.
        if let Some(after) = deed.after.as_ref().filter(|_| open || deed.what == RouteDeed::Press(Key::Back))
        {
            let print = landmarks::fingerprint(after);
            let begin = kept.iter().rposition(|earlier| landmarks::fingerprint(&earlier.before) == print);
            if let Some(begin) =
                begin.filter(|begin| !kept[*begin..].iter().any(|deed| has_left_a_trace(deed)))
            {
                kept.truncate(begin);
                if !open || kept.iter().any(|earlier| earlier.what == deed.what) {
                    continue;
                }
            }
        }
        // Somebody was away for a moment, and the app came back as it was left.
        let as_left = |last: &&Deed| match (&last.after, &deed.after) {
            (Some(left), Some(now)) => landmarks::fingerprint(left) == landmarks::fingerprint(now),
            _ => false,
        };
        if open && kept.last().is_some_and(as_left) {
            continue;
        }
        // An app that was opened twice in a row had not been left on its first page.
        kept.pop_if(|last| open && last.what == deed.what);
        kept.push(deed);
    }
    kept
}

/// It was more than a step on the way: something was written, switched, or touched that is still there and has changed
/// something around it. Whether that can be seen on the page that it has led back to does not matter.
fn has_left_a_trace(deed: &Deed) -> bool {
    match &deed.what {
        RouteDeed::Write { .. } => true,
        // It is only kept because the task speaks of it, or because the list cannot tell what came of it.
        _ if deed.looks_the_same() => target(&deed.what).is_some(),
        RouteDeed::Tap(looks) | RouteDeed::DoubleTap(looks) | RouteDeed::Hold(looks) => {
            let Some(after) = &deed.after else { return true };
            let tree = Tree::new(after);
            let there = tactotum_core::route::find(&tree, looks).and_then(|found| tree.node(found.node));
            // An open tab only shows another part of the app.
            deed.new_state().is_some() || there.is_some_and(|node| !node.selected)
        }
        _ => false,
    }
}

fn step(deed: &Deed, old: &[RouteStep], anew: &BTreeSet<String>) -> RouteStep {
    let then = deed
        .after
        .as_ref()
        .map(|after| landmarks::news(Some(&deed.before), &Tree::new(after)))
        .unwrap_or_default();
    let known = deed.known.and_then(|known| old.get(known));
    if let Some(known) = known {
        let tree = deed.after.as_ref().map(Tree::new);
        // Signs that were not there today are none.
        let still: Vec<_> = known
            .then
            .iter()
            .filter(|landmark| tree.as_ref().is_some_and(|tree| landmark.is_on(tree)))
            .cloned()
            .collect();
        let then = if still.is_empty() { then } else { still };
        return RouteStep { deed: deed.what.clone(), then, missed: 0, ..known.clone() };
    }
    let replaced = deed.instead_of.and_then(|index| old.get(index));
    let missed = replaced.map_or(0, |step| step.missed + 1);
    RouteStep {
        deed: deed.what.clone(),
        package: deed.before.package.clone(),
        then,
        judgement: anew.contains(&deed.what.in_words())
            || replaced.is_some_and(|step| step.judgement)
            || missed > MISSES,
        now_and_then: closes_something(deed),
        missed,
    }
}

/// It has closed something that nobody had asked for.
fn closes_something(deed: &Deed) -> bool {
    let RouteDeed::Tap(looks) = &deed.what else { return false };
    let tree = Tree::new(&deed.before);
    way_past(&tree).and_then(|id| tactotum_core::route::Looks::of(&tree, id)).is_some_and(|way| way == *looks)
}

/// A route always begins by opening its app, wherever the phone is. An icon on the home screen is not needed for that.
fn begin_with_an_app(steps: &mut Vec<RouteStep>, deeds: &[&Deed], apps: &[App]) {
    let open = |step: &RouteStep| matches!(step.deed, RouteDeed::Open { .. });
    let first_open = steps.iter().position(open);
    // What was done on the home screen before the app was opened leads nowhere.
    if let Some(first) = first_open {
        let package = opened(&steps[first]).unwrap_or_default().to_owned();
        if steps[..first].iter().all(|step| step.package != package) {
            steps.drain(..first);
        }
        return;
    }
    let app = deeds.iter().find_map(|deed| {
        let after = deed.after.as_ref()?;
        let left_home = is_home(&deed.before) && !is_home(after);
        left_home.then(|| after.package.clone())
    });
    let app = app
        .or_else(|| deeds.first().map(|deed| deed.before.package.clone()))
        .filter(|package| !package.is_empty());
    let Some(package) = app else { return };
    let from = steps.iter().position(|step| step.package == package).unwrap_or(steps.len());
    steps.drain(..from);
    let label = apps.iter().find(|app| app.package == package).map(|app| app.label.clone());
    let deed = RouteDeed::Open { label: label.unwrap_or_default(), package: package.clone() };
    steps.insert(0, RouteStep { deed, package, ..RouteStep::default() });
}

/// The home screen itself, and not a page of it that another app has borrowed.
pub fn is_home(screen: &Screen) -> bool {
    let is_home = |package: &str| package.contains("launcher") || package.contains(".home");
    is_home(&screen.package) && screen.shown_by().is_none_or(is_home)
}

fn opened(step: &RouteStep) -> Option<&str> {
    match &step.deed {
        RouteDeed::Open { package, .. } => Some(package),
        _ => None,
    }
}

/// The steps of the model that might have to be decided anew another day, in words. Those that the instructions name,
/// those without an alternative, and those of which it is known already, need not be asked about.
pub fn doubtful(trace: &[Deed], instructions: &str, old: Option<&Route>) -> Vec<String> {
    let wanted =
        format!(" {} ", comparable(instructions).replace(|letter: char| !letter.is_alphanumeric(), " "));
    let mentions = |text: &str| {
        let words = comparable(text);
        let words: Vec<&str> = words
            .split(|letter: char| !letter.is_alphanumeric())
            .filter(|word| word.chars().count() > 1)
            .collect();
        let there = words.iter().filter(|word| wanted.contains(&format!(" {word} "))).count();
        !words.is_empty() && there * 10 >= words.len() * 6
    };
    let mut doubtful: Vec<String> = Vec::new();
    let known = |deed: &&Deed| {
        let replaced = deed.instead_of.and_then(|index| old?.steps.get(index));
        deed.known.is_some() || replaced.is_some_and(|step| step.judgement)
    };
    for deed in without_detours(trace, instructions).into_iter().filter(|deed| !known(deed)) {
        let open = match &deed.what {
            RouteDeed::Write { text, .. } => !mentions(text),
            other => target(other).is_some_and(|looks| {
                !mentions(looks.called()) && looks.seen_as.is_empty() && has_alternatives(&deed.before, other)
            }),
        };
        let words = deed.what.in_words();
        if open && !doubtful.contains(&words) {
            doubtful.push(words);
        }
    }
    doubtful
}

/// There are others of its kind beside it, and they are contents rather than parts of the app.
pub fn has_alternatives(screen: &Screen, deed: &RouteDeed) -> bool {
    let tree = Tree::new(screen);
    let Some(looks) = target(deed) else { return false };
    let Some(found) = tactotum_core::route::find(&tree, looks) else { return true };
    let Some(node) = tree.node(found.node) else { return true };
    // Android's own settings and rows of tabs are ways, not contents. The same goes for what closes something.
    if screen.package.contains("settings")
        || screen.shown_by().is_some_and(|by| by.contains("settings"))
        || way_past(&tree) == Some(found.node)
    {
        return false;
    }
    // The entries of a list share their name in the app's code. A button with a name of its own, such as "Play" between
    // "Previous" and "Next", is a part of the app and the same every day.
    let alike = |other: &&tactotum_core::screen::Node| {
        other.class == node.class
            && other.touchable()
            && other.name == node.name
            && (!node.name.is_empty() || other.parent == node.parent)
    };
    let mut others = screen.nodes.iter().filter(alike).filter(|other| !std::ptr::eq(*other, node)).peekable();
    let tabs =
        node.selected || screen.nodes.iter().any(|other| other.selected && other.parent == node.parent);
    others.peek().is_some() && !tabs && !node.checkable
}
