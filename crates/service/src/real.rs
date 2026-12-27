//! The real phones, models, desktop, keyring and clock.

mod desktop;
mod keyring;
mod mind;
#[cfg(any(test, feature = "pretend"))]
mod nobody;
mod phones;

use std::sync::Arc;

use tactotum_store::Folders;

pub use keyring::SystemKeyring;
pub use mind::{RealMinds, RealPilot, hint};

use crate::clock::SystemClock;
use crate::world::World;

/// The real world.
pub fn world(folders: &Folders) -> World {
    World {
        phones: phones::RealPhones::find(),
        minds: Arc::new(RealMinds::default()),
        pilot: Arc::new(RealPilot),
        desktop: Arc::new(desktop::RealDesktop::default()),
        keyring: Arc::new(SystemKeyring::new(folders.all()[0])),
        clock: Arc::new(SystemClock),
    }
}

#[cfg(any(test, feature = "pretend"))]
pub use nobody::NoDesktop;
