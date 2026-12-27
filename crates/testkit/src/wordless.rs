//! A messenger whose button for sending says nothing about itself, as in the one that Android brings along.

use tactotum_core::screen::{Node, Rect};

use crate::page::Drawn;

/// How wide the picture beside the field is.
const WIDTH: i32 = 170;

/// Puts a picture beside the field for the message: an arrow if there is something to send, and else somebody's face. Both
/// can be touched, and nothing tells one from the other but what they look like.
pub fn without_words(drawn: &mut Drawn) {
    let nodes = &mut drawn.screen.nodes;
    let Some(field) = nodes.iter().position(|node| node.editable && node.hint == "Write a message") else {
        return;
    };
    let whole = nodes[field].bounds;
    nodes[field].hint = "Send message".into();
    nodes[field].bounds.right = whole.right - WIDTH - 20;
    let picture = Node {
        class: "ImageButton".into(),
        parent: nodes[field].parent,
        bounds: Rect { left: whole.right - WIDTH, ..whole },
        clickable: true,
        enabled: true,
        ..Node::default()
    };
    if let Some(button) = nodes.iter().position(|node| node.text == "Send") {
        nodes[button] = picture;
    } else {
        nodes.push(picture);
        drawn.keys.push("face".into());
    }
}
