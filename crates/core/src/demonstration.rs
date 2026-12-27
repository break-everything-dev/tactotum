//! What a person does on the phone while showing how something is done.
//!
//! The device watches and fills this in; the pilot turns it into instructions in plain English and into a route.

use serde::{Deserialize, Serialize};

use crate::{
    gesture::Key,
    screen::{NodeId, Point, Screen},
};

/// Everything that was shown, from the beginning to the end.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Demonstration {
    /// What was done, in order.
    pub moments: Vec<Moment>,
    /// What the screen showed when the person had finished.
    pub last: Option<Screen>,
}

/// One thing that the person did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Moment {
    /// Since the beginning, in milliseconds.
    pub at_millis: u64,
    /// What was on the screen just before the finger came down.
    pub before: Screen,
    /// What the person did.
    pub deed: Deed,
}

/// What a person can do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Deed {
    /// Brought an app to the front, from the home screen or from anywhere else.
    Opened {
        /// Its package.
        package: String,
    },
    /// Touched briefly.
    Tapped {
        /// Where.
        at: Point,
        /// The innermost thing there that does something when tapped, or the innermost thing at all.
        node: Option<NodeId>,
    },
    /// Touched twice in a row.
    DoubleTapped {
        /// Where.
        at: Point,
        /// What is there.
        node: Option<NodeId>,
    },
    /// Touched and held.
    Held {
        /// Where.
        at: Point,
        /// What is there.
        node: Option<NodeId>,
    },
    /// Drew a line with the finger, which moves a list most of the time.
    Swiped {
        /// Where the finger came down.
        from: Point,
        /// Where it left.
        to: Point,
        /// How long it took, in milliseconds.
        millis: u32,
    },
    /// Changed what is in a field. One deed for everything that was typed there in one go.
    Wrote {
        /// The field.
        node: Option<NodeId>,
        /// What is in it afterwards. Empty if it is a secret.
        text: String,
        /// The field holds a password. What was typed is never passed on.
        secret: bool,
    },
    /// Pressed a key, or made the gesture that stands for it.
    Pressed(Key),
}
