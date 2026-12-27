//! The screen as a model reads it: one short line for each thing that matters, with a number if it can be touched.
//!
//! ```text
//! [1] button "Navigate up"
//! - "Living room"
//! [2] switch "Ceiling lamp" is OFF
//! [3] field "Write a message" = "Hello"
//! ```

use std::{collections::BTreeMap, fmt::Write};

use tactotum_core::{
    guard::is_beside_a_message,
    route::{Looks, Place},
    screen::{Node, NodeId, Screen, tree::Tree},
    text::plain,
    words::comparable,
};

/// More lines than these no model reads with care. The rest can be reached by scrolling.
const MOST_LINES: usize = 90;
/// What is written on a button.
const LONGEST_LABEL: usize = 60;
/// A text that only has to be read.
const LONGEST_TEXT: usize = 160;

/// A screen, ready to be shown to a model.
#[derive(Debug, Clone, Default)]
pub struct View {
    /// The lines.
    pub text: String,
    /// The things with a number, beginning with 1.
    things: Vec<NodeId>,
    /// The list says too little to go by: a game, a map, a video. Somebody has to look at it.
    pub says_little: bool,
}

impl View {
    /// Writes a screen down.
    pub fn of(screen: &Screen) -> Self {
        Self::after(screen, &BTreeMap::new())
    }

    /// The same, if some things were touched here without any effect, and how often.
    pub fn after(screen: &Screen, vain: &BTreeMap<NodeId, u32>) -> Self {
        let tree = Tree::new(screen);
        let mut view = Self::default();
        let labels: Vec<String> = screen
            .iter()
            .map(|(id, node)| if node.touchable() { comparable(&tree.label(id)) } else { String::new() })
            .collect();
        let mut lines = 0;
        for (id, node) in screen.iter().filter(|(_, node)| !node.bounds.is_empty()) {
            let line = if node.touchable() {
                if is_only_a_box(&tree, id) {
                    continue;
                }
                let twice = labels.iter().filter(|label| **label == labels[id.0 as usize]).count() > 1;
                let line = view.thing(&tree, id, node, twice);
                let times = vain.get(&id).copied().unwrap_or_default();
                line.map(|line| view.not_again(line, times))
            } else {
                reading(&tree, id, node)
            };
            let Some(line) = line else { continue };
            lines += 1;
            if lines > MOST_LINES {
                view.text.push_str("(There is more. Scroll to see it.)\n");
                break;
            }
            view.text.push_str(&line);
            view.text.push('\n');
        }
        if screen.nodes.iter().any(|node| node.scrollable && is_large(node, screen, 5)) {
            view.text.push_str("(This can be scrolled.)\n");
        }
        if screen.keyboard {
            view.text.push_str("(The keyboard is open.)\n");
        }
        let words = screen.nodes.iter().filter(|node| !node.says().is_empty()).count();
        let blank = screen.nodes.iter().any(|node| {
            node.says().is_empty()
                && is_large(node, screen, 2)
                && tree_is_leaf(screen, node)
                && !node.class.contains("Recycler")
        });
        view.says_little = words == 0 || words <= 3 && blank;
        view
    }

    /// The first time may have been too early. The second time it loses its number, so that nobody can try it for ever.
    fn not_again(&mut self, line: String, times: u32) -> String {
        match times {
            0 => line,
            1 => format!("{line} (touched before, and nothing happened)"),
            _ => {
                self.things.pop();
                let line = line.split_once("] ").map_or(line.as_str(), |(_, line)| line);
                format!("- {line} (touched twice, nothing happens)")
            }
        }
    }

    /// The thing with this number.
    pub fn thing_at(&self, number: i64) -> Option<NodeId> {
        usize::try_from(number).ok()?.checked_sub(1).and_then(|index| self.things.get(index)).copied()
    }

    fn thing(&mut self, tree: &Tree<'_>, id: NodeId, node: &Node, twice: bool) -> Option<String> {
        let texts = tree.texts(id);
        let name = texts.first().copied().unwrap_or_default();
        if !node.enabled {
            // Without a number nobody tries to touch it.
            return (!name.is_empty()).then(|| format!("- \"{}\" (greyed out)", data(name, LONGEST_LABEL)));
        }
        self.things.push(id);
        let mut line = format!("[{}] {}", self.things.len(), role(node));
        let beside = if texts.is_empty() { tree.beside(id) } else { Vec::new() };
        let said = if node.editable {
            // What is in a field comes after what it is for.
            let what_for = [&node.hint, &node.description].into_iter().find(|text| !text.is_empty());
            what_for.map(String::as_str).or_else(|| beside.first().copied()).unwrap_or_default()
        } else if name.is_empty() {
            beside.first().copied().unwrap_or_default()
        } else {
            name
        };
        if texts.is_empty() && !node.editable && is_beside_a_message(tree.screen(), id) {
            // What stands near it by chance, such as the last message, would only lead astray.
            line.push_str(" without a word, beside your text: it probably sends it");
        } else if said.is_empty() {
            let looks = Looks::of(tree, id)?;
            let named = node.short_name().replace(['_', '-'], " ");
            if named.is_empty() {
                let _ = write!(line, " ({})", place(looks.place));
            } else {
                let _ = write!(line, " named \"{}\" ({})", data(&named, LONGEST_LABEL), place(looks.place));
            }
        } else {
            let _ = write!(line, " \"{}\"", data(said, LONGEST_LABEL));
            // The text only stands near it, and its name knows better.
            let named = node.short_name().replace(['_', '-'], " ");
            if texts.is_empty() && !node.editable && named.split(' ').any(|word| word == "send") {
                let _ = write!(line, " named \"{}\"", data(&named, LONGEST_LABEL));
            }
        }
        if node.editable {
            if node.password {
                line.push_str(" (secret)");
            } else if !node.text.is_empty() && node.text != node.hint {
                let _ = write!(line, " = \"{}\"", data(&node.text, LONGEST_TEXT));
            }
            if node.focused {
                line.push_str(" (the cursor is here)");
            }
        } else {
            // A switch says whether it is on; the words for that need not be repeated.
            let state = |text: &&&str| node.checkable && matches!(comparable(text).as_str(), "on" | "off");
            let more = texts.iter().chain(&beside).skip(1).filter(|text| !state(text));
            let more: Vec<String> = more.take(4).map(|text| data(text, LONGEST_LABEL)).collect();
            if !more.is_empty() {
                let _ = write!(line, " ({})", more.join(" · "));
            }
        }
        if node.checkable {
            line.push_str(if node.checked { " is ON" } else { " is OFF" });
        }
        if node.selected {
            line.push_str(" (open now)");
        }
        // Two things with the same name can only be told apart by what is beside them.
        if twice && !said.is_empty() && !node.checkable {
            let near = Looks::of(tree, id)
                .map(|looks| looks.near.first().cloned().unwrap_or_else(|| place(looks.place).into()));
            let _ = write!(line, " near \"{}\"", data(&near.unwrap_or_default(), 40));
        }
        Some(line)
    }
}

/// What a page calls itself: the first thing at its top that can be read and does nothing.
pub fn title(screen: &Screen) -> Option<&str> {
    let tree = Tree::new(screen);
    let at_the_top = |node: &Node| node.bounds.centre().y < screen.size.height / 5;
    screen
        .iter()
        .filter(|(id, node)| at_the_top(node) && !node.says().is_empty() && tree.touched(*id).is_none())
        .map(|(_, node)| node.says())
        .next()
}

/// A text that belongs to nothing that can be touched.
fn reading(tree: &Tree<'_>, id: NodeId, node: &Node) -> Option<String> {
    let says = node.says();
    if says.is_empty() || tree.touched(id).is_some() || belongs_to_switch(tree, id) {
        return None;
    }
    Some(format!("- \"{}\"", data(says, LONGEST_TEXT)))
}

/// The text stands beside a switch that says nothing itself, and has been written down with it.
fn belongs_to_switch(tree: &Tree<'_>, id: NodeId) -> bool {
    let Some(line) = tree.parent(id) else { return false };
    tree.within(line).any(|inside| {
        tree.node(inside).is_some_and(|node| node.checkable)
            && tree.texts(inside).is_empty()
            && tree.beside(inside).iter().any(|label| tree.node(id).is_some_and(|node| node.says() == *label))
    })
}

/// A box that reacts, says nothing, and only has others in it that react too.
fn is_only_a_box(tree: &Tree<'_>, id: NodeId) -> bool {
    tree.texts(id).is_empty()
        && !tree.node(id).is_some_and(|node| node.checkable || node.editable)
        && tree.within(id).skip(1).any(|inside| tree.node(inside).is_some_and(Node::touchable))
}

fn tree_is_leaf(screen: &Screen, node: &Node) -> bool {
    screen.nodes.last().is_some_and(|last| std::ptr::eq(last, node))
        || !screen.nodes.iter().any(|other| {
            other
                .parent
                .and_then(|parent| screen.node(parent))
                .is_some_and(|parent| std::ptr::eq(parent, node))
        })
}

/// It takes up one part in so many of the screen, or more.
fn is_large(node: &Node, screen: &Screen, part: i64) -> bool {
    let area = |width: i32, height: i32| i64::from(width.max(0)) * i64::from(height.max(0));
    let bounds = node.bounds;
    area(bounds.right - bounds.left, bounds.bottom - bounds.top) * part
        >= area(screen.size.width, screen.size.height)
}

fn role(node: &Node) -> &'static str {
    let class = node.class.as_str();
    if node.editable {
        "field"
    } else if node.checkable {
        if class.contains("CheckBox") { "checkbox" } else { "switch" }
    } else if node.says().is_empty() && class.contains("Image")
        || class == "ImageButton"
        || class == "ImageView"
    {
        "icon"
    } else {
        "button"
    }
}

/// Such as `top right`.
fn place(place: Place) -> &'static str {
    match (place.y, place.x) {
        (..333, ..333) => "top left",
        (..333, 667..) => "top right",
        (..333, _) => "top",
        (667.., ..333) => "bottom left",
        (667.., 667..) => "bottom right",
        (667.., _) => "bottom",
        (_, ..333) => "left",
        (_, 667..) => "right",
        _ => "middle",
    }
}

/// A text from the phone that cannot be mistaken for ours: on one line, without quotation marks and without the
/// signs with which we begin and end what is quoted.
pub fn data(text: &str, longest: usize) -> String {
    let harmless = |letter: char| match letter {
        '"' => '\'',
        '<' => '‹',
        '>' => '›',
        '[' => '(',
        ']' => ')',
        _ => letter,
    };
    plain(text, longest).chars().map(harmless).collect()
}

/// The same for a page with several lines.
pub fn page(text: &str, longest: usize) -> String {
    let harmless = |letter: char| match letter {
        '<' => '‹',
        '>' => '›',
        letter if letter.is_control() && letter != '\n' => ' ',
        _ => letter,
    };
    text.chars().take(longest).map(harmless).collect()
}
