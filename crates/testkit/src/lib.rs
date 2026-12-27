//! A made-up phone with made-up apps, and a model with a script.
//!
//! [`FakePhone`] is a [`Phone`](tactotum_core::ports::Phone) on which nearly everything can go wrong that goes
//! wrong on a real one, in the same way each time. [`ScriptedModel`] is a [`Model`](tactotum_core::ports::Model)
//! that says what it was told to say.

mod apps;
mod dress;
mod layout;
mod letters;
mod model;
mod page;
mod paint;
mod phone;
mod popup;
mod trouble;
mod wordless;
mod world;

pub use apps::chatter::HOSTILE;
pub use dress::{Dress, Language};
pub use model::ScriptedModel;
pub use page::{Drawn, Page, SCREEN, photograph};
pub use paint::Stroke;
pub use phone::{Counts, FakePhone, Pace};
pub use trouble::Trouble;
pub use world::HOME;
