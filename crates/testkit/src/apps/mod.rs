//! The made-up apps. Each is a small machine: what it shows depends on its state, and a touch changes the state.

mod bank;
mod bazaar;
pub mod chatter;
mod gems;
mod lumen;
mod mosaic;
mod preferences;
mod tonic;

use serde_json::Value;

use crate::{page::Page, paint::Colour, popup::Popup};

/// A made-up app.
pub trait App: Send {
    /// Its package.
    fn package(&self) -> &'static str;

    /// The name under its icon.
    fn label(&self) -> &'static str;

    /// Its colour.
    fn colour(&self) -> Colour;

    /// What it shows now.
    fn page(&self) -> Page;

    /// Something was done to a thing on its page.
    fn touched(&mut self, touch: Touch<'_>, around: &mut Around);

    /// The key "back". `false`: there is nothing to go back to, so the app is left.
    fn back(&mut self) -> bool {
        false
    }

    /// It was brought to the front.
    fn opened(&mut self, _around: &mut Around) {}

    /// Something on it moves all the time.
    fn restless(&self) -> bool {
        false
    }

    /// Night has passed.
    fn new_day(&mut self) {}

    /// What has become of it, for tests to look at.
    fn facts(&self) -> Value;
}

/// What was done to a thing, by its key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Touch<'a> {
    /// Touched briefly.
    Tap(&'a str),
    /// Touched and held.
    Hold(&'a str),
    /// The field holds this now.
    Write(&'a str, &'a str),
    /// The key at the lower right of the keyboard, while the cursor was in this field.
    Enter(&'a str),
}

/// What an app can cause outside itself.
#[derive(Debug, Default)]
pub struct Around {
    /// It has to load for so many milliseconds.
    pub loads: u64,
    /// Something lies over it now.
    pub popup: Option<Popup>,
    /// The place where an advertisement might come up.
    pub break_for_adverts: bool,
}

/// All apps, in the order in which they stand on the home screen.
pub fn all() -> Vec<Box<dyn App>> {
    vec![
        Box::new(lumen::Lumen::default()),
        Box::new(gems::Gems::default()),
        Box::new(chatter::Chatter::default()),
        Box::new(bazaar::Bazaar::default()),
        Box::new(tonic::Tonic::default()),
        Box::new(mosaic::Mosaic::default()),
        Box::new(preferences::Preferences::default()),
        Box::new(bank::Bank),
    ]
}
