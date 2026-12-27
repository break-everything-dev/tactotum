//! What the window shows and says, as plain functions of what is known. No Qt, no socket, no clock.
//!
//! Every page has a function `view` that makes a structure with exactly what the page shows. Its fields are
//! what QML asks for, by the same names.
#![allow(missing_docs)] // The fields of the views are named after what is seen; more would only repeat it.

pub mod bounds;
pub mod changes;
pub mod colours;
pub mod day;
pub mod decoder;
pub mod diff;
pub mod draft;
pub mod editor;
pub mod known;
pub mod markdown;
pub mod models;
pub mod notebooks;
pub mod phone;
pub mod run;
pub mod schedule;
pub mod settings;
pub mod shell;
pub mod tasks;
pub mod time;
