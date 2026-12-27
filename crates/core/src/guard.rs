//! The gate that every gesture passes. See decision 5.
//!
//! [`Phone::act`](crate::ports::Phone::act) takes a [`Cleared`] intent, and [`Guard::clear`] is the only way to
//! get one.

use crate::gesture::Intent;

/// An intent that the guard has let through. Cannot be made anywhere else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cleared(Intent);

impl Cleared {
    /// What was let through.
    pub const fn intent(&self) -> &Intent {
        &self.0
    }
}
