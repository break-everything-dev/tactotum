//! The real phones, models, desktop, keyring and clock.

mod mind;
mod nobody;
mod phones;

use std::sync::Arc;

use crate::clock::SystemClock;
use crate::world::World;

/// The real world.
pub fn world() -> World {
    World {
        phones: phones::RealPhones::find(),
        minds: Arc::new(mind::RealMinds),
        pilot: Arc::new(mind::RealPilot),
        desktop: Arc::new(NoDesktop),
        keyring: Arc::new(nobody::NoKeyring),
        clock: Arc::new(SystemClock),
    }
}

pub use nobody::NoDesktop;
