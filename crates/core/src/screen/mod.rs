//! What is on a phone's screen, as Android tells it to assistive technology.

pub mod tree;

use serde::{Deserialize, Serialize};

/// A place on the screen in pixels, from the upper left corner, as the screen is turned now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Point {
    /// To the right.
    pub x: i32,
    /// Downwards.
    pub y: i32,
}

/// Width and height in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Size {
    /// Width.
    pub width: i32,
    /// Height.
    pub height: i32,
}

/// A part of the screen. `right` and `bottom` are the first pixels outside.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Rect {
    /// First column.
    pub left: i32,
    /// First row.
    pub top: i32,
    /// First column outside.
    pub right: i32,
    /// First row outside.
    pub bottom: i32,
}

impl Rect {
    /// The middle, which is where a finger would go.
    pub const fn centre(self) -> Point {
        Point { x: i32::midpoint(self.left, self.right), y: i32::midpoint(self.top, self.bottom) }
    }

    /// Nothing can be seen of it.
    pub const fn is_empty(self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }

    /// The point lies inside.
    pub const fn contains(self, point: Point) -> bool {
        point.x >= self.left && point.x < self.right && point.y >= self.top && point.y < self.bottom
    }
}

/// Counts how often another window has come to the front since the helper was started.
///
/// A gesture carries the generation of the screen that it was meant for. The helper refuses it if the
/// number is no longer the same, so that a tap cannot land on something that has popped up meanwhile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
pub struct Generation(pub u64);

/// The place of a [`Node`] in [`Screen::nodes`]. Only good for the screen that it came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
pub struct NodeId(pub u32);

/// One thing on the screen: a button, a text, a list, or a box around others.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Node {
    /// The box that it lies in. Always earlier in the list than the node itself.
    pub parent: Option<NodeId>,
    /// The class of the widget without its package, such as `Button` or `RecyclerView`.
    pub class: String,
    /// The name that the makers of the app gave it, such as `com.example:id/play`. Survives translations.
    pub name: String,
    /// The text that can be read.
    pub text: String,
    /// What a screen reader would say instead of, or in addition to, the text.
    pub description: String,
    /// The faint text in an empty field.
    pub hint: String,
    /// Where it can be seen, already cut to the visible part.
    pub bounds: Rect,
    /// Does something when tapped.
    pub clickable: bool,
    /// Does something when held.
    pub long_clickable: bool,
    /// Holds more than can be seen.
    pub scrollable: bool,
    /// Can be written into.
    pub editable: bool,
    /// Can be switched on and off.
    pub checkable: bool,
    /// Is switched on.
    pub checked: bool,
    /// Is the chosen one among several, such as the open tab.
    pub selected: bool,
    /// Has the cursor.
    pub focused: bool,
    /// Is not greyed out.
    pub enabled: bool,
    /// Its text is a secret. The helper never sends what is in it.
    pub password: bool,
}

/// Everything on the screen at one moment.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Screen {
    /// Which windows it belongs to.
    pub generation: Generation,
    /// Which look at the phone this was. Numbers of nodes belong to one look, even if the windows stay the same.
    pub look: u64,
    /// The package of the app in front, such as `com.example.player`.
    pub package: String,
    /// The part of the app, such as `com.example.player.MainActivity`. Empty if Android did not say.
    pub activity: String,
    /// The app that the page in front was opened from, or the same as `package`: some pages of the settings belong to
    /// another package, and an app may show a page of the browser. Empty if Android did not say.
    pub task: String,
    /// Packages of all windows that can be seen, the front one first: a dialogue of the system or a payment sheet
    /// lies over the app that has asked for it.
    pub windows: Vec<String>,
    /// How large the screen is, as it is turned now.
    pub size: Size,
    /// The keyboard is open.
    pub keyboard: bool,
    /// The app forbids pictures of itself.
    pub secret: bool,
    /// Nothing can be seen in front yet, because an app is still starting or another one is still leaving: look again
    /// in a moment. An app that paints itself is not blank, it only has few nodes.
    pub blank: bool,
    /// The things on it, every box before what lies in it.
    pub nodes: Vec<Node>,
}

impl Screen {
    /// This app is in front, with a page of its own or with one that it has borrowed. Not if the notices lie over it.
    pub fn is_of(&self, package: &str) -> bool {
        !package.is_empty() && (self.package == package || self.task == package && !self.is_shade())
    }

    /// The notices, the quick settings or the lock screen are in front, whatever app lies beneath.
    pub fn is_shade(&self) -> bool {
        self.package == "com.android.systemui"
    }

    /// The node with this number.
    pub fn node(&self, id: NodeId) -> Option<&Node> {
        self.nodes.get(id.0 as usize)
    }

    /// All nodes with their numbers.
    pub fn iter(&self) -> impl Iterator<Item = (NodeId, &Node)> {
        self.nodes.iter().enumerate().map(|(index, node)| (NodeId(index as u32), node))
    }
}

/// How a picture is packed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PictureFormat {
    /// Small, good enough to look at.
    Jpeg,
    /// Exact.
    Png,
}

/// A picture of the screen.
#[derive(Clone, PartialEq, Eq)]
pub struct Picture {
    /// Which windows it shows.
    pub generation: Generation,
    /// How the bytes are packed.
    pub format: PictureFormat,
    /// Its own size, which may be smaller than the screen's.
    pub size: Size,
    /// How large the screen was, to translate places in the picture into places on the screen.
    pub screen: Size,
    /// The file.
    pub bytes: Vec<u8>,
}

impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Picture")
            .field("size", &self.size)
            .field("format", &self.format)
            .field("bytes", &self.bytes.len())
            .finish_non_exhaustive()
    }
}
