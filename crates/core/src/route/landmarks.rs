//! Telling whether one has got to the right place.

use super::Landmark;
use crate::{
    screen::{Node, NodeId, Screen, tree::Tree},
    words::{changes_daily, comparable, timeless},
};

/// So many are enough to know a place.
const ENOUGH: usize = 6;
/// Longer texts are contents, not signs.
const LONGEST: usize = 40;

impl Landmark {
    /// What can be remembered of a thing, or `None` if nothing about it will be the same another day.
    fn of(tree: &Tree<'_>, id: NodeId, node: &Node) -> Option<Self> {
        if node.editable || node.password || node.bounds.is_empty() {
            return None;
        }
        // A switch is known by what stands beside it.
        let says =
            if node.checkable { tree.beside(id).first().copied().unwrap_or_default() } else { node.says() };
        let lasting = says.chars().count() <= LONGEST && !changes_daily(says);
        let text = if lasting { says.to_owned() } else { String::new() };
        let checked = node.checkable.then_some(node.checked);
        (!text.is_empty() || !node.name.is_empty() && !says.is_empty()).then(|| Self {
            name: node.name.clone(),
            text,
            checked,
        })
    }

    /// It can be seen on this screen.
    pub fn is_on(&self, tree: &Tree<'_>) -> bool {
        tree.screen().iter().any(|(id, node)| {
            if self.checked.is_some() && self.checked != node.checkable.then_some(node.checked) {
                return false;
            }
            let says = if node.checkable {
                tree.beside(id).first().copied().unwrap_or_default()
            } else {
                node.says()
            };
            let same_name = !self.name.is_empty() && self.name == node.name;
            if self.text.is_empty() { same_name } else { comparable(says) == comparable(&self.text) }
        })
    }
}

/// What a screen shows that the one before did not. In the order in which it is read.
pub fn news(before: Option<&Screen>, now: &Tree<'_>) -> Vec<Landmark> {
    let before = before.map(Tree::new);
    let mut found: Vec<Landmark> = Vec::new();
    // What says something is a better sign than what merely has a name.
    let all = now.screen().iter().filter_map(|(id, node)| Landmark::of(now, id, node));
    let (speaking, silent): (Vec<_>, Vec<_>) = all.partition(|landmark| !landmark.text.is_empty());
    for landmark in speaking.into_iter().chain(silent) {
        let known = before.as_ref().is_some_and(|before| landmark.is_on(before));
        if !known && !found.contains(&landmark) {
            found.push(landmark);
        }
        if found.len() == ENOUGH {
            break;
        }
    }
    found
}

/// Most of these can be seen. Nothing can be said if there are none.
pub fn are_here(landmarks: &[Landmark], tree: &Tree<'_>) -> bool {
    if landmarks.is_empty() {
        return false;
    }
    // How a switch stands is not negotiable; that a text has changed is.
    let (switches, others): (Vec<_>, Vec<_>) =
        landmarks.iter().partition(|landmark| landmark.checked.is_some());
    let seen = others.iter().filter(|landmark| landmark.is_on(tree)).count();
    switches.iter().all(|landmark| landmark.is_on(tree))
        && (others.is_empty() || seen * 10 >= others.len() * 6)
}

/// What makes this screen this screen, for noticing that one has been here before. Numbers and dates count, since a
/// counter that has moved is a change.
pub fn fingerprint(screen: &Screen) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    screen.package.hash(&mut hasher);
    screen.activity.hash(&mut hasher);
    for node in &screen.nodes {
        // The clock in the corner and a song that plays do not make another place of it.
        if !is_clock(&node.text) {
            node.text.hash(&mut hasher);
        }
        (&node.description, node.checked, node.selected, node.enabled).hash(&mut hasher);
        (node.bounds.left / 8, node.bounds.top / 8).hash(&mut hasher);
    }
    hasher.finish()
}

/// `9:41`, `1:23 / 4:05`
fn is_clock(text: &str) -> bool {
    text.contains(':') && timeless(text) == "#"
}

/// The same place with other contents: only how it is built counts.
pub fn shape(screen: &Screen) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    screen.package.hash(&mut hasher);
    screen.activity.hash(&mut hasher);
    for node in &screen.nodes {
        (&node.name, &node.class, timeless(&node.text)).hash(&mut hasher);
    }
    hasher.finish()
}
