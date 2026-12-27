//! What can be done to a phone.

use serde::{Deserialize, Serialize};

use crate::screen::{Generation, NodeId, Point};

/// Where a finger goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    /// A thing from the list.
    Node(NodeId),
    /// A place that was found in a picture.
    Point(Point),
}

/// Where a list is moved to: `Down` shows what is further down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    /// Show what is further up.
    Up,
    /// Show what is further down.
    Down,
    /// Show what is to the left.
    Left,
    /// Show what is to the right.
    Right,
}

/// Keys that every phone has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Key {
    /// One step back.
    Back,
    /// To the home screen.
    Home,
    /// The apps that were used last.
    Recents,
    /// What the keyboard has at the lower right: go, search, send, next line.
    Enter,
    /// Delete the character before the cursor.
    Backspace,
    /// Open the notices.
    Notifications,
    /// Open the quick settings.
    QuickSettings,
    /// Louder.
    VolumeUp,
    /// Softer.
    VolumeDown,
    /// Start or halt whatever is playing.
    PlayPause,
}

/// One thing done to the phone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Gesture {
    /// Bring an app to the front, starting it if need be.
    Open {
        /// Its package.
        package: String,
        /// At its first page, wherever it was left. What was begun in it and not kept, such as a message that has not
        /// been sent, may be lost.
        #[serde(default)]
        afresh: bool,
    },
    /// Touch briefly.
    Tap(Target),
    /// Touch twice in a row.
    DoubleTap(Target),
    /// Touch and hold.
    Hold(Target),
    /// Write into a field.
    Write {
        /// The field, or the one that has the cursor.
        target: Option<Target>,
        /// What to write. Any script.
        text: String,
        /// Remove what is there first.
        replace: bool,
    },
    /// Move a list by about one screen.
    Scroll {
        /// The list, or the largest one that can be moved.
        target: Option<Target>,
        /// Which way.
        direction: Direction,
    },
    /// Draw a line with the finger.
    Swipe {
        /// Where the finger goes down.
        from: Point,
        /// Where it leaves.
        to: Point,
        /// How long it takes, in milliseconds.
        millis: u32,
    },
    /// Press a key.
    Press(Key),
}

impl Gesture {
    /// Brings an app to the front as it was left.
    pub fn open(package: impl Into<String>) -> Self {
        Self::Open { package: package.into(), afresh: false }
    }
}

/// A gesture together with the screen that it was meant for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Intent {
    /// What to do.
    pub gesture: Gesture,
    /// The screen that whoever wanted it was looking at.
    pub seen: Generation,
    /// The look that the numbers of its nodes come from: see [`Screen::look`](crate::screen::Screen::look).
    pub look: u64,
}
