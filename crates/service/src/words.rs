//! Steps of a route and of a demonstration, in words for people.

use tactotum_core::demonstration::{Deed, Moment};
use tactotum_core::gesture::Key;
use tactotum_core::route::{Route, RouteDeed};
use tactotum_core::screen::{NodeId, Screen};
use tactotum_core::text::plain;

/// Nobody reads more of the text on a button.
const LONGEST: usize = 60;

/// How a task is done: `Open Lumen`, `Tap “Living room”`. The names in it come from the phone, so they are cleaned.
pub fn route(route: &Route) -> Vec<String> {
    let steps = route.steps.iter().filter(|step| step.deed != RouteDeed::Nothing);
    steps.map(|step| plain(&step.in_words(), 3 * LONGEST)).collect()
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
