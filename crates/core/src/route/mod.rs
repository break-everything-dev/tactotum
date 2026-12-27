//! How to get something done, as it was found out in an earlier run. See decision 3.
//!
//! A route never says *where* something was, only what it looked like, in several ways. Finding it again on
//! another screen is the job of [`find()`].

mod find;
pub mod landmarks;
mod looks;
mod telling;

use serde::{Deserialize, Serialize};

use crate::gesture::{Direction, Key};

pub use find::{Found, find};
pub use telling::{key_name, way};

/// Changes when routes of an older version cannot be walked any more. They are forgotten then. Those of version 1 may
/// send without writing first.
pub const VERSION: u32 = 2;

/// The way to the goal.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Route {
    /// [`VERSION`] when it was written.
    pub version: u32,
    /// The instructions that it was found for. Others need another route.
    pub instructions: String,
    /// What to do, in order.
    pub steps: Vec<RouteStep>,
    /// What the screen shows when the goal has been reached.
    pub arrival: Vec<Landmark>,
    /// What to tell the owner at the end. `None`: that depends on what the screen says, so the model is asked.
    pub says: Option<String>,
    /// How often it was walked to the end without asking a model.
    pub walked: u32,
    /// How many runs in a row it has not led to the goal. It is forgotten after a few.
    pub failed: u32,
}

/// One step of a route.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RouteStep {
    /// What to do.
    pub deed: RouteDeed,
    /// The app that was in front.
    pub package: String,
    /// What the screen should show afterwards.
    pub then: Vec<Landmark>,
    /// It depends on what the screen says, so it is decided anew each time.
    pub judgement: bool,
    /// It closes something that is not always there, such as an advertisement.
    pub now_and_then: bool,
    /// How often in a row it did not fit and somebody else had to find the way.
    pub missed: u32,
}

/// What to do in a step.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RouteDeed {
    /// Nothing. Only there so that a step has a beginning.
    #[default]
    Nothing,
    /// Bring an app to the front.
    Open {
        /// Its package.
        package: String,
        /// What people call it.
        label: String,
    },
    /// Touch briefly.
    Tap(Looks),
    /// Touch twice in a row.
    DoubleTap(Looks),
    /// Touch and hold.
    Hold(Looks),
    /// Write into a field.
    Write {
        /// The field.
        field: Looks,
        /// What to write.
        text: String,
        /// Remove what is there first.
        replace: bool,
    },
    /// Move a list by about one screen, until the thing that is wanted next can be seen.
    Scroll {
        /// The list, or the largest one.
        list: Option<Looks>,
        /// Which way.
        direction: Direction,
    },
    /// Draw a line. In thousandths of the screen.
    Swipe {
        /// Where the finger goes down.
        from: Place,
        /// Where it leaves.
        to: Place,
        /// How long it takes, in milliseconds.
        millis: u32,
    },
    /// Press a key.
    Press(Key),
}

/// A place in thousandths of the width and the height of the screen, so that it means something on another one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Place {
    /// To the right.
    pub x: i32,
    /// Downwards.
    pub y: i32,
}

/// What a thing looks like, in several ways, because each of them may change.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Looks {
    /// The name that the makers of the app gave it. Survives translations, but not always updates.
    pub name: String,
    /// Nothing else on the screen had this name. The lines of a list all have the same.
    pub alone: bool,
    /// What can be read on it, including the texts of what lies in it.
    pub text: String,
    /// What a screen reader would say.
    pub description: String,
    /// The faint text in an empty field.
    pub hint: String,
    /// The class of the widget.
    pub class: String,
    /// What it was described as when it could only be seen in a picture: `the gear at the top right`. Then all
    /// else is empty, and it has to be looked for in a picture again.
    pub seen_as: String,
    /// Whether it was switched on, if it can be, before it was touched. A switch that is already where it should
    /// be is left alone.
    pub checked: Option<bool>,
    /// It was the chosen one among several already, such as the open tab, before it was touched.
    pub selected: bool,
    /// The names of the boxes that it lies in, the innermost first.
    pub within: Vec<String>,
    /// What can be read near it, the nearest first.
    pub near: Vec<String>,
    /// Roughly where its middle was.
    pub place: Place,
}

/// Something that the screen shows if all is well.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Landmark {
    /// The name that the makers of the app gave it, if it has one.
    pub name: String,
    /// What can be read on it. Empty if that changes from day to day.
    pub text: String,
    /// Whether it is switched on, if that matters.
    pub checked: Option<bool>,
}
