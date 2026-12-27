//! Steps of a route and of a demonstration, in words for people.

use tactotum_core::demonstration::{Deed, Moment};
use tactotum_core::gesture::Key;
use tactotum_core::phone::App;
use tactotum_core::route::{Route, RouteDeed};
use tactotum_core::screen::{NodeId, Screen, tree::Tree};
use tactotum_core::text::plain;

/// Nobody reads more of the text on a button.
const LONGEST: usize = 60;

/// How a task is done: `Open Lumen`, `Tap “Living room”`. The names in it come from the phone, so they are cleaned.
pub fn route(route: &Route) -> Vec<String> {
    let steps = route.steps.iter().filter(|step| step.deed != RouteDeed::Nothing);
    steps.map(|step| plain(&step.in_words(), 3 * LONGEST)).collect()
}

/// What a person has just done: `Tapped “Play”`.
pub fn shown(moment: &Moment, apps: &[App]) -> String {
    let on = |node: &Option<NodeId>| name(&moment.before, *node);
    match &moment.deed {
        Deed::Opened { package } => {
            let app = apps.iter().find(|app| app.package == *package && !app.label.trim().is_empty());
            format!("Opened {}", plain(app.map_or(package, |app| &app.label), LONGEST))
        }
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
    let tree = Tree::new(screen);
    // What was hit may be the text or the picture on a button.
    let Some(id) = node.map(|id| tree.touched(id).unwrap_or(id)) else { return "the screen".to_owned() };
    let Some(node) = tree.node(id) else { return "the screen".to_owned() };
    let words = if node.editable {
        // What is in a field is nobody's business here, only what it is for.
        [node.hint.as_str(), &node.description].into_iter().find(|words| !words.trim().is_empty())
    } else {
        tree.texts(id).first().copied().or_else(|| tree.beside(id).first().copied())
    };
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

#[cfg(test)]
mod tests {
    use tactotum_core::screen::{Node, Point};

    use super::*;

    fn saw(nodes: Vec<Node>, node: u32) -> String {
        let before = Screen { nodes, ..Screen::default() };
        let deed = Deed::Tapped { at: Point::default(), node: Some(NodeId(node)) };
        shown(&Moment { at_millis: 0, before, deed }, &[])
    }

    #[test]
    fn a_line_in_a_list_is_called_after_what_stands_in_it() {
        let row = Node { clickable: true, ..Node::default() };
        let text = |text: &str| Node { parent: Some(NodeId(0)), text: text.into(), ..Node::default() };
        let nodes = vec![row, text("Living room"), text("All off")];
        assert_eq!(saw(nodes.clone(), 0), "Tapped “Living room”");
        assert_eq!(saw(nodes, 2), "Tapped “Living room”", "the same when the small print was hit");
    }

    #[test]
    fn what_is_in_a_field_is_not_told() {
        let field =
            Node { editable: true, text: "a secret plan".into(), hint: "Message".into(), ..Node::default() };
        assert_eq!(saw(vec![field.clone()], 0), "Tapped “Message”");
        assert_eq!(saw(vec![Node { hint: String::new(), ..field }], 0), "Tapped something without a name");
    }
}
