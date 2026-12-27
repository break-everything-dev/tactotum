//! Finding out whether a gesture still means what it meant when its author looked at the screen.

use tactotum_core::gesture::{Gesture, Key, Target};
use tactotum_core::screen::{Node, NodeId, Point, Screen, tree::Tree};

/// The same gesture on the screen as it is now. `None` if what was meant is not there any more, if there are several
/// like it, or if something else lies at its place.
pub fn again(old: &Screen, now: &Screen, gesture: Gesture) -> Option<Gesture> {
    let find = |target: Target| {
        if !is_same_window(old, now) {
            return None;
        }
        match target {
            Target::Node(id) => find_again(old, id, now).map(Target::Node),
            Target::Point(point) => is_same_place(old, now, point).then_some(target),
        }
    };
    Some(match gesture {
        Gesture::Tap(target) => Gesture::Tap(find(target)?),
        Gesture::DoubleTap(target) => Gesture::DoubleTap(find(target)?),
        Gesture::Hold(target) => Gesture::Hold(find(target)?),
        Gesture::Write { target: Some(target), text, replace } => {
            Gesture::Write { target: Some(find(target)?), text, replace }
        }
        Gesture::Scroll { target: Some(target), direction } => {
            Gesture::Scroll { target: Some(find(target)?), direction }
        }
        // These go where the cursor is.
        gesture @ (Gesture::Write { target: None, .. } | Gesture::Press(Key::Enter)) => {
            if !is_same_window(old, now) || cursor(old) != cursor(now) {
                return None;
            }
            gesture
        }
        // The others mean the same everywhere.
        other => other,
    })
}

/// Whether a gesture speaks of a thing by its number in a list.
pub const fn names_a_thing(gesture: &Gesture) -> bool {
    matches!(
        gesture,
        Gesture::Tap(Target::Node(_))
            | Gesture::DoubleTap(Target::Node(_))
            | Gesture::Hold(Target::Node(_))
            | Gesture::Write { target: Some(Target::Node(_)), .. }
            | Gesture::Scroll { target: Some(Target::Node(_)), .. }
    )
}

fn is_same_window(old: &Screen, now: &Screen) -> bool {
    old.generation == now.generation && old.package == now.package
}

fn cursor(screen: &Screen) -> Option<(&str, &str)> {
    screen.nodes.iter().find(|node| node.focused).map(|node| (node.name.as_str(), node.hint.as_str()))
}

/// Whether there is at a place what was there before. If the list knows nothing about it, as in a game or between two
/// lines, at least everything that it does know has to be the same.
fn is_same_place(old: &Screen, now: &Screen, point: Point) -> bool {
    match (under(old, point), under(now, point)) {
        (None, None) => old.nodes.iter().map(Node::says).eq(now.nodes.iter().map(Node::says)),
        (before, there) => before == there,
    }
}

/// What a finger would hit there, and what is written on it. A box that says nothing and does nothing is nothing.
fn under(screen: &Screen, point: Point) -> Option<(&str, &str, bool, Vec<&str>)> {
    let tree = Tree::new(screen);
    let id = tree.at(point)?;
    let node = screen.node(id)?;
    let texts = tree.texts(id);
    let is_something = !texts.is_empty() || node.touchable() && !node.name.is_empty();
    is_something.then_some((&node.class, &node.name, node.checked, texts))
}

/// Numbers shift when a list moves, so it has to be the same thing, and there has to be only one like it.
fn find_again(old: &Screen, wanted: NodeId, now: &Screen) -> Option<NodeId> {
    let node = old.node(wanted)?;
    let label = Tree::new(old).label(wanted);
    let tree = Tree::new(now);
    let same = |id: NodeId, other: &Node| {
        other.class == node.class && other.name == node.name && tree.label(id) == label
    };
    let alike: Vec<(NodeId, &Node)> = now.iter().filter(|(id, other)| same(*id, other)).collect();
    let in_place = alike.iter().find(|(id, other)| *id == wanted && other.bounds == node.bounds);
    match (in_place, alike.as_slice()) {
        (Some((id, _)), _) | (None, [(id, _)]) => Some(*id),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use tactotum_core::screen::Rect;

    use super::*;

    fn page(labels: &[&str]) -> Screen {
        let button = |(top, label): (i32, &&str)| Node {
            class: "Button".into(),
            text: (*label).into(),
            clickable: true,
            enabled: true,
            bounds: Rect { left: 0, top, right: 100, bottom: top + 50 },
            ..Node::default()
        };
        Screen { nodes: (0..).step_by(50).zip(labels).map(button).collect(), ..Screen::default() }
    }

    const fn number(id: u32) -> Gesture {
        Gesture::Tap(Target::Node(NodeId(id)))
    }

    const fn place(y: i32) -> Gesture {
        Gesture::Tap(Target::Point(Point { x: 50, y }))
    }

    #[test]
    fn a_number_never_means_something_else_than_when_it_was_said() {
        let old = page(&["Kitchen", "Hall"]);
        assert_eq!(again(&old, &old, number(1)), Some(number(1)));
        assert_eq!(again(&old, &page(&["Attic", "Kitchen", "Hall"]), number(1)), Some(number(2)));
        for now in [page(&["Attic", "Cellar"]), page(&["Hall", "Attic", "Hall"])] {
            assert_eq!(again(&old, &now, number(1)), None);
        }
        assert_eq!(again(&old, &old, number(7)), None);
    }

    #[test]
    fn a_place_is_only_good_for_what_was_there() {
        let old = page(&["Continue", "Close"]);
        assert_eq!(again(&old, &page(&["£9.99 a month", "Close"]), place(75)), Some(place(75)));
        assert_eq!(again(&old, &page(&["£9.99 a month", "Continue", "Close"]), place(75)), None);
        assert_eq!(again(&old, &page(&["Continue"]), place(75)), None, "it is gone");
        assert_eq!(again(&old, &old, place(900)), Some(place(900)), "a game says nothing about its places");
        assert_eq!(again(&old, &page(&["Buy", "Close"]), place(900)), None, "but this is another page");
    }

    #[test]
    fn another_window_is_another_screen_but_leaving_is_always_possible() {
        let old = page(&["Continue"]);
        let now = Screen { package: "com.example.other".into(), ..old.clone() };
        assert_eq!(again(&old, &now, number(0)), None);
        assert_eq!(again(&old, &now, place(25)), None);
        assert_eq!(again(&old, &now, Gesture::Press(Key::Enter)), None);
        assert_eq!(again(&old, &now, Gesture::Press(Key::Home)), Some(Gesture::Press(Key::Home)));
    }
}
