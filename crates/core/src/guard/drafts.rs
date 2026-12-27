//! What stands in the fields of a page, and whether it would go out.
//!
//! Whoever does something on a phone sends only what they have written themselves. Who has written what is for the
//! caller to remember; here is what has to be known of the page for that.

use super::{
    Field, Guard, Refusal,
    page::{Page, split_name},
};
use crate::{
    gesture::{Gesture, Target},
    screen::{Node, NodeId, Screen, tree::Tree},
    task::Allowed,
    words::comparable,
};

impl Guard {
    /// Whether this sends something to somebody.
    pub fn is_sending(&self, screen: &Screen, gesture: &Gesture) -> bool {
        let nothing_goes_out = Allowed { send: false, delete: true, apps: Vec::new() };
        matches!(self.clear(screen, gesture.clone(), &nothing_goes_out), Err(Refusal::Send(_)))
    }

    /// Fields with something in them that would go out with a message.
    pub fn filled<'s>(&self, screen: &'s Screen) -> Vec<(NodeId, &'s Node)> {
        let has_text = |node: &Node| {
            node.editable
                && !node.password
                && !node.text.trim().is_empty()
                && node.text.trim() != node.hint.trim()
        };
        let filled = screen.iter().filter(|(_, node)| has_text(node));
        filled.filter(|(id, _)| self.field(screen, *id) != Field::Search).collect()
    }

    /// What is written into this field is for other people: its name says so, or there is a button beside it that sends.
    pub fn goes_to_somebody(&self, screen: &Screen, id: NodeId) -> bool {
        let sends = |id: NodeId| self.is_sending(screen, &Gesture::Tap(Target::Node(id)));
        match self.field(screen, id) {
            Field::Message => true,
            Field::Search => false,
            Field::Recipient | Field::Other => screen
                .iter()
                .any(|(id, node)| node.touchable() && !node.editable && node.enabled && sends(id)),
        }
    }
}

/// Names that only say that something can be touched.
const SAYS_NOTHING: [&str; 16] = [
    "button",
    "btn",
    "image",
    "img",
    "icon",
    "ic",
    "view",
    "iv",
    "ib",
    "fab",
    "action",
    "id",
    "container",
    "right",
    "end",
    "floating",
];

/// Nothing can be read on this, and its name says nothing either, but it stands in one line with a message that has been
/// written. In messengers that is the arrow that sends it. Often it is the picture of somebody before that.
pub fn is_beside_a_message(screen: &Screen, id: NodeId) -> bool {
    stands_beside_a_message(&Page::new(screen), id)
}

pub(super) fn stands_beside_a_message(page: &Page<'_>, id: NodeId) -> bool {
    let tree = &page.tree;
    let Some(thing) = tree.node(id).filter(|node| node.touchable() && !node.editable && !node.checkable)
    else {
        return false;
    };
    let named = || {
        split_name(thing.short_name()).words.split(' ').any(|word| {
            !word.is_empty()
                && !SAYS_NOTHING.contains(&word)
                && !word.chars().all(|letter| letter.is_ascii_digit())
        })
    };
    if !tree.texts(id).is_empty() || named() {
        return false;
    }
    let middle = thing.bounds.centre();
    tree.screen().iter().any(|(field, node)| {
        let height = thing.bounds.bottom - thing.bounds.top;
        let in_line = (node.bounds.top - height / 2..=node.bounds.bottom + height / 2).contains(&middle.y);
        node.editable
            && !node.text.trim().is_empty()
            && node.text.trim() != node.hint.trim()
            && in_line
            && !node.bounds.contains(middle)
            && page.is_message_field(field)
            && !page.is_search_field(field)
    })
}

/// The field that is written into: the one that is meant, or the one with the cursor.
pub fn field_of(screen: &Screen, target: Option<&Target>) -> Option<NodeId> {
    match target {
        Some(Target::Node(id)) => Some(*id),
        Some(Target::Point(point)) => Tree::new(screen).at(*point),
        None => screen.iter().find(|(_, node)| node.focused).map(|(id, _)| id),
    }
}

/// The same words. An app may put a blank behind them, or make a picture of a smiley.
pub fn is_same(one: &str, other: &str) -> bool {
    let letters = |text: &str| -> String {
        text.chars().filter(|letter| letter.is_alphanumeric()).flat_map(char::to_lowercase).collect()
    };
    let (one, other) = (one.trim(), other.trim());
    !one.is_empty() && (one == other || !letters(one).is_empty() && letters(one) == letters(other))
}

/// All words of the one stand in the other, in this order and as whole words.
pub fn stands_in(text: &str, other: &str) -> bool {
    let words = |text: &str| {
        let words = comparable(text);
        let words: Vec<&str> =
            words.split(|letter: char| !letter.is_alphanumeric()).filter(|word| !word.is_empty()).collect();
        format!(" {} ", words.join(" "))
    };
    !text.trim().is_empty() && words(other).contains(&words(text))
}

/// The same field on another look at the page. One without a name and a hint is like any other.
pub fn is_same_field(one: &Node, other: &Node) -> bool {
    one.editable
        && other.editable
        && (&one.name, &one.hint, &one.class) == (&other.name, &other.hint, &other.class)
        && !(one.name.is_empty() && one.hint.is_empty())
}
