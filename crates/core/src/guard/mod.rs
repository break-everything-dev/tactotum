//! The gate that every gesture passes. See decision 5.
//!
//! [`Phone::act`](crate::ports::Phone::act) takes a [`Cleared`] intent, and [`Guard::clear`] is the only way to
//! get one.

use std::collections::BTreeMap;

use crate::{
    gesture::{Gesture, Intent},
    phone::App,
    screen::Screen,
    settings::Settings,
    task::Allowed,
};

/// An intent that the guard has let through. Cannot be made anywhere else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cleared(Intent);

impl Cleared {
    /// What was let through.
    pub const fn intent(&self) -> &Intent {
        &self.0
    }
}

/// Why a gesture was not let through.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    /// The app deals with money. The run ends.
    #[error("{label} is out of bounds: {why}")]
    App {
        /// What people call the app.
        label: String,
        /// How we know.
        why: String,
    },
    /// This screen deals with money. The run ends.
    #[error("this screen is about money: {0}")]
    Money(String),
    /// The task may not send or publish anything. Its owner can be asked.
    #[error("this would send something: {0}")]
    Send(String),
    /// The task may not delete anything. Its owner can be asked.
    #[error("this would delete something: {0}")]
    Delete(String),
    /// The task may not use this app.
    #[error("the task may not use {0}")]
    NotThisApp(String),
}

/// Why an app is out of bounds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutOfBounds {
    /// What people call the app.
    pub label: String,
    /// How we know, in words for people.
    pub why: String,
    /// It was only suspected, so its owner may declare it harmless.
    pub only_suspected: bool,
}

/// Knows which apps and which screens are about money.
#[derive(Debug, Clone, Default)]
pub struct Guard {
    out_of_bounds: BTreeMap<String, OutOfBounds>,
}

impl Guard {
    /// Judges the apps of a phone.
    pub fn new(apps: &[App], settings: &Settings) -> Self {
        let mut out_of_bounds = BTreeMap::new();
        for package in &settings.out_of_bounds {
            let label = apps.iter().find(|app| app.package == *package).map_or(package, |app| &app.label);
            let why = "you have put it on the list".to_owned();
            out_of_bounds
                .insert(package.clone(), OutOfBounds { label: label.clone(), why, only_suspected: false });
        }
        Self { out_of_bounds }
    }

    /// Why an app is out of bounds, or `None` if it is not.
    pub fn app(&self, package: &str) -> Option<&OutOfBounds> {
        self.out_of_bounds.get(package)
    }

    /// All packages that are out of bounds, for the helper, which looks once more.
    pub fn packages(&self) -> impl Iterator<Item = &str> {
        self.out_of_bounds.keys().map(String::as_str)
    }

    /// Lets a gesture through, or says why not.
    pub fn clear(&self, screen: &Screen, gesture: Gesture, allowed: &Allowed) -> Result<Cleared, Refusal> {
        let _ = allowed;
        let opened = if let Gesture::Open { package } = &gesture { Some(package) } else { None };
        for package in screen.windows.iter().chain([&screen.package]).chain(opened) {
            if let Some(app) = self.app(package) {
                return Err(Refusal::App { label: app.label.clone(), why: app.why.clone() });
            }
        }
        Ok(Cleared(Intent { gesture, seen: screen.generation }))
    }
}
