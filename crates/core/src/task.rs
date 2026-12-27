//! A task: what to do, in plain English.

use serde::{Deserialize, Serialize};

use crate::phone::PhoneId;

/// The name of a task's file without its ending, such as `evening-lights`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TaskId(pub String);

/// What a task remembers from one run to the next.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Memory {
    /// Nothing. Each run stands alone.
    #[default]
    Off,
    /// A notebook of its own.
    Own,
    /// A notebook that it shares with other tasks, by name.
    Shared(String),
}

/// What to do if somebody is using the phone when a task is due.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WhenInUse {
    /// Wait until the phone has been left alone for a while.
    #[default]
    Wait,
    /// Skip this time.
    Skip,
    /// Do it all the same.
    Run,
}

/// What a task may do beyond looking, tapping and writing. Never includes money.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Allowed {
    /// Send or publish something that other people see. Without it the run stops and asks.
    pub send: bool,
    /// Delete, uninstall or reset something. Without it the run stops and asks.
    pub delete: bool,
    /// Packages that it may use. Empty: every app that does not deal with money.
    pub apps: Vec<String>,
}

/// A task as its owner has written it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    /// The name of its file.
    pub id: TaskId,
    /// What people call it.
    pub title: String,
    /// What to do, in plain English.
    pub instructions: String,
    /// When, in plain English, as it was written. Empty: only when told to.
    pub when: String,
    /// The schedule is in force.
    pub enabled: bool,
    /// On which phone, or on the only one.
    pub phone: Option<PhoneId>,
    /// What it remembers.
    pub memory: Memory,
    /// What it may do.
    pub allowed: Allowed,
    /// What to do if somebody is using the phone.
    pub in_use: WhenInUse,
    /// Give up after this many minutes.
    pub minutes: u32,
    /// Keep a film of each run.
    pub film: bool,
    /// Which set of models from the settings to use instead of the usual one.
    pub models: Option<String>,
}
