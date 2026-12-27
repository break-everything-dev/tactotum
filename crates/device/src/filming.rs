//! Keeping the moving image as a film.

use std::{path::PathBuf, time::Duration};

use crate::Trouble;

/// The screen is being filmed. The file can be played at any time, even if this computer loses its power now.
#[derive(Debug)]
pub struct Filming {}

/// A finished film.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filmed {
    /// Where it is.
    pub path: PathBuf,
    /// How long it is.
    pub length: Duration,
    /// How large the file is.
    pub bytes: u64,
}

impl Filming {
    /// How far the film is now, for [`Step::at_millis`](tactotum_core::run::Step).
    pub fn position(&self) -> Duration {
        Duration::ZERO
    }

    /// Ends the film.
    pub async fn finish(self) -> Result<Filmed, Trouble> {
        Err(Trouble::NotConnected)
    }
}
