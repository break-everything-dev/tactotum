//! A service that only pretends, for tests, for pictures of the window, and for working on it without a phone.
//!
//! It has a made-up phone with made-up apps and invented tasks, remembers what it is told, and answers everything
//! that the protocol knows. Nothing that it says about anybody is true.
#![allow(missing_docs)]

mod crowd;
mod glass;
mod made_up;
mod service;
mod state;
mod steps;
mod stories;

pub use crate::bridge::testing::run_qml_tests;
pub use made_up::Scene;
pub use service::{Pretend, moment};
