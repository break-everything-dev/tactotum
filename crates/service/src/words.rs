//! Steps of a route and of a demonstration, in words for people.

use tactotum_core::demonstration::{Deed, Moment};
use tactotum_core::gesture::{Direction, Key};
use tactotum_core::route::{Looks, Route, RouteDeed};
use tactotum_core::screen::{NodeId, Screen};
use tactotum_core::text::plain;

/// Nobody reads more of the text on a button.
const LONGEST: usize = 60;

/// How a task is done: `Open Lumen`, `Tap “Living room”`.
pub fn route(route: &Route) -> Vec<String> {
    let steps = route.steps.iter().filter(|step| step.deed != RouteDeed::Nothing);
    steps
        .map(|step| {
            let what = deed(&step.deed);
            match (step.judgement, step.now_and_then) {
                (true, _) => format!("{what} (decided anew each time)"),
                (_, true) => format!("{what} (if it is there)"),
                _ => what,
            }
        })
        .collect()
}

fn deed(deed: &RouteDeed) -> String {
    match deed {
        RouteDeed::Nothing => String::new(),
        RouteDeed::Open { package, label } => {
            format!("Open {}", plain(if label.is_empty() { package } else { label }, LONGEST))
        }
        RouteDeed::Tap(looks) => format!("Tap {}", thing(looks)),
        RouteDeed::DoubleTap(looks) => format!("Tap {} twice", thing(looks)),
        RouteDeed::Hold(looks) => format!("Hold {}", thing(looks)),
        RouteDeed::Write { field, text, .. } => {
            format!("Write “{}” into {}", plain(text, LONGEST), thing(field))
        }
        RouteDeed::Scroll { direction: way, .. } => format!("Scroll {}", direction(*way)),
        RouteDeed::Swipe { .. } => "Swipe".to_owned(),
        RouteDeed::Press(which) => format!("Press {}", key(*which)),
    }
}

fn thing(looks: &Looks) -> String {
    let words = [&looks.text, &looks.description, &looks.hint, &looks.seen_as];
    match words.into_iter().find(|words| !words.trim().is_empty()) {
        Some(words) => format!("“{}”", plain(words, LONGEST)),
        None if looks.name.is_empty() => "something without a name".to_owned(),
        None => plain(looks.name.rsplit('/').next().unwrap_or_default(), LONGEST).replace('_', " "),
    }
}

/// What a person has just done: `Tapped “Play”`.
pub fn shown(moment: &Moment) -> String {
    let on = |node: &Option<NodeId>| name(&moment.before, *node);
    match &moment.deed {
        Deed::Opened { package } => format!("Opened {}", plain(package, LONGEST)),
        Deed::Tapped { node, .. } => format!("Tapped {}", on(node)),
        Deed::DoubleTapped { node, .. } => format!("Tapped {} twice", on(node)),
        Deed::Held { node, .. } => format!("Held {}", on(node)),
        Deed::Swiped { .. } => "Swiped".to_owned(),
        Deed::Wrote { node, secret: true, .. } => format!("Wrote a secret into {}", on(node)),
        Deed::Wrote { node, text, .. } => format!("Wrote “{}” into {}", plain(text, LONGEST), on(node)),
        Deed::Pressed(which) => format!("Pressed {}", key(*which)),
    }
}

fn name(screen: &Screen, node: Option<NodeId>) -> String {
    let Some(node) = node.and_then(|id| screen.node(id)) else { return "the screen".to_owned() };
    let words =
        [&node.text, &node.description, &node.hint].into_iter().find(|words| !words.trim().is_empty());
    words
        .map_or_else(|| "something without a name".to_owned(), |words| format!("“{}”", plain(words, LONGEST)))
}

const fn direction(way: Direction) -> &'static str {
    match way {
        Direction::Up => "up",
        Direction::Down => "down",
        Direction::Left => "to the left",
        Direction::Right => "to the right",
    }
}

const fn key(key: Key) -> &'static str {
    match key {
        Key::Back => "Back",
        Key::Home => "Home",
        Key::Recents => "Recent apps",
        Key::Enter => "Enter",
        Key::Backspace => "Delete",
        Key::Notifications => "Notifications",
        Key::QuickSettings => "Quick settings",
        Key::VolumeUp => "Volume up",
        Key::VolumeDown => "Volume down",
        Key::PlayPause => "Play or pause",
    }
}
