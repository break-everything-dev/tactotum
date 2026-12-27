//! Describing a thing in several ways, so that it can be found again when one of them has changed.

use super::{Looks, Place};
use crate::screen::{Node, NodeId, Point, Screen, tree::Tree};

/// More texts than these do not make a thing easier to find.
const NEAR: usize = 5;
const WITHIN: usize = 4;

impl Place {
    /// Where a point is on a screen of this size.
    pub fn of(point: Point, screen: &Screen) -> Self {
        let part =
            |value: i32, of: i32| (i64::from(value) * 1000 / i64::from(of.max(1))).clamp(0, 1000) as i32;
        Self { x: part(point.x, screen.size.width), y: part(point.y, screen.size.height) }
    }

    /// Where it is on this screen.
    pub fn on(self, screen: &Screen) -> Point {
        let part = |value: i32, of: i32| {
            let place = i64::from(value) * i64::from(of) / 1000;
            place.clamp(0, i64::from((of - 1).max(0))) as i32
        };
        Point { x: part(self.x, screen.size.width), y: part(self.y, screen.size.height) }
    }

    /// How far apart two places are.
    pub fn distance(self, other: Self) -> f32 {
        let (x, y) = ((self.x - other.x) as f32, (self.y - other.y) as f32);
        x.hypot(y)
    }
}

impl Looks {
    /// Describes a thing on a screen. `None` if there is no such thing.
    pub fn of(tree: &Tree<'_>, id: NodeId) -> Option<Self> {
        let node = tree.node(id)?;
        // What somebody has written into a field is not what the field looks like.
        let own = if node.editable {
            Vec::new()
        } else if node.checkable && tree.texts(id).is_empty() {
            // A switch is called after what stands beside it.
            tree.beside(id)
        } else {
            tree.texts(id)
        };
        let text = own.first().copied().filter(|text| *text != node.description.trim()).unwrap_or_default();
        let mut near: Vec<String> = own.iter().skip(1).map(|text| (*text).to_owned()).collect();
        near.extend(neighbours(tree, id).into_iter().map(ToOwned::to_owned));
        near.truncate(NEAR);
        let within =
            tree.around(id).filter_map(|around| tree.node(around)).filter(|around| !around.name.is_empty());
        Some(Self {
            name: node.name.clone(),
            alone: !node.name.is_empty()
                && tree.screen().nodes.iter().filter(|other| other.name == node.name).count() == 1,
            text: text.to_owned(),
            description: node.description.trim().to_owned(),
            hint: node.hint.trim().to_owned(),
            class: node.class.clone(),
            seen_as: String::new(),
            checked: node.checkable.then_some(node.checked),
            selected: node.selected,
            within: within.take(WITHIN).map(|around| around.name.clone()).collect(),
            near,
            place: Place::of(node.bounds.centre(), tree.screen()),
        })
    }

    /// Something that can only be seen in a picture.
    pub fn seen(what: &str, at: Point, screen: &Screen) -> Self {
        Self { seen_as: what.to_owned(), place: Place::of(at, screen), ..Self::default() }
    }

    /// What people would call it.
    pub fn called(&self) -> &str {
        [&self.text, &self.description, &self.hint, &self.seen_as]
            .into_iter()
            .chain(self.near.first())
            .find(|text| !text.is_empty())
            .map_or("", String::as_str)
    }
}

/// What can be read beside a thing: in the same box, or in the ones around it, the nearest first.
fn neighbours<'a>(tree: &Tree<'a>, id: NodeId) -> Vec<&'a str> {
    let mut found: Vec<&str> = Vec::new();
    let mut inside = id;
    for around in tree.around(id).take(4) {
        let mut children: Vec<NodeId> =
            tree.children(around).iter().filter(|child| **child != inside).copied().collect();
        children.sort_by_key(|child| child.0.abs_diff(inside.0));
        for child in &children {
            for text in tree.within(*child).filter_map(|id| tree.node(id)).map(Node::says) {
                if !text.is_empty() && !found.contains(&text) {
                    found.push(text);
                }
            }
        }
        if found.len() >= NEAR {
            break;
        }
        inside = around;
    }
    found.truncate(NEAR);
    found
}
