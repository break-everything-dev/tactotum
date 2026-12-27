//! Watching what a person does, to make a task of it.

use tactotum_core::demonstration::{Demonstration, Moment};

use crate::Trouble;

/// Somebody is showing something. Dropping it forgets what was shown.
#[derive(Debug)]
pub struct Showing {}

impl Showing {
    /// Waits for the next thing that the person does. `None` if the phone is lost.
    pub async fn next(&mut self) -> Option<Moment> {
        None
    }

    /// The person has finished: everything that was shown.
    pub async fn finish(self) -> Result<Demonstration, Trouble> {
        Err(Trouble::NotConnected)
    }
}
