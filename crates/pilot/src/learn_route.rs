//! Making a route of what was done, or mending the one that was walked.

use std::collections::BTreeSet;

use tactotum_core::{
    gesture::Key,
    route::{Route, RouteDeed, RouteStep, VERSION, landmarks},
    run::Outcome,
    screen::{Screen, tree::Tree},
    words::{changes_daily, comparable},
};

use crate::{doubts::words, flight::Flight, job::RouteNews, obstacles::way_past, trace::Deed, walk::target};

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
            };
            let Some(mut route) = learn(&walked, say) else { return RouteNews::Same };
            route.walked = old.map_or(0, |old| old.walked) + u32::from(flight.walked_alone);
            RouteNews::Keep(route)
        }
        Outcome::Failed(_) => match old {
            Some(old) if old.failed + 1 >= PATIENCE => RouteNews::Forget,
            Some(old) => RouteNews::Keep(Route { failed: old.failed + 1, ..old.clone() }),
            None => RouteNews::Same,
        },
        // Neither money nor the owner's finger says anything about the route.
        _ => RouteNews::Same,
    }
}

/// Makes a route. `None` if nothing was done that is worth it.
pub fn learn(walked: &Walked<'_>, say: &str) -> Option<Route> {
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
    begin_with_an_app(&mut steps, &deeds);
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
        // Most keys do things that cannot be seen on the screen. "Enter" does not.
        let unseen = matches!(deed.what, RouteDeed::Press(key) if key != Key::Enter);
        if deed.was_in_vain() && !open && !unseen && !speaks_of_it(deed, &kept) {
            continue;
        }
        kept.push(deed);
        // "Back" that leads to a screen on which something else was tried before: that something was a mistake. If it had
        // left a trace, such as a message or a reward, the screen would not be the same.
        if let (RouteDeed::Press(Key::Back), Some(after)) = (&deed.what, &deed.after) {
            let print = landmarks::fingerprint(after);
            let harmless = |deed: &&Deed| !matches!(deed.what, RouteDeed::Write { .. });
            let begin = kept.iter().rposition(|earlier| landmarks::fingerprint(&earlier.before) == print);
            if let Some(begin) = begin.filter(|begin| kept[*begin..].iter().all(harmless)) {
                kept.truncate(begin);
            }
        }
    }
    kept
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
fn begin_with_an_app(steps: &mut Vec<RouteStep>, deeds: &[&Deed]) {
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
    let is_home = |screen: &Screen| screen.package.contains("launcher") || screen.package.contains(".home");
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
    let deed = RouteDeed::Open { label: String::new(), package: package.clone() };
    steps.insert(0, RouteStep { deed, package, ..RouteStep::default() });
}

fn opened(step: &RouteStep) -> Option<&str> {
    match &step.deed {
        RouteDeed::Open { package, .. } => Some(package),
        _ => None,
    }
}

/// What was said at the end, if it will be true tomorrow as well. Not if somebody wanted to know something, and not if
/// there is a number in it.
fn lasting(say: &str, instructions: &str) -> Option<String> {
    (!asks_something(instructions) && !changes_daily(say)).then(|| say.to_owned())
}

/// The owner wants to know something, rather than only have something done.
pub fn asks_something(instructions: &str) -> bool {
    const WANTS_TO_KNOW: [&str; 21] = [
        "tell me",
        "let me know",
        "what",
        "how many",
        "how much",
        "which",
        "who",
        "when",
        "whether",
        "check",
        "find out",
        "look up",
        "report",
        "summar",
        "read",
        "list",
        "note",
        "remember",
        "write down",
        "?",
        "say ",
    ];
    let wanted = comparable(instructions);
    WANTS_TO_KNOW.iter().any(|words| wanted.contains(words)) || instructions.contains('?')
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
    if screen.package.contains("settings") || way_past(&tree) == Some(found.node) {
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
