//! A notice on the phone before a task begins.

/// What to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// The first line: `Tactotum starts “Evening lights” in 5 minutes`.
    pub title: String,
    /// The second line.
    pub text: String,
    /// Offer the buttons *Skip*, *Later* and *Start now*.
    pub buttons: bool,
}

/// What the person has tapped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// Leave it out this time.
    Skip,
    /// Put it off.
    Later,
    /// Do not wait any longer.
    StartNow,
}

/// A notice on the phone. Dropping it takes it away.
#[derive(Debug)]
pub struct Posted {}

impl Posted {
    /// The phone can show buttons and tell us about them. If not, [`Posted::answer`] never returns.
    pub const fn has_buttons(&self) -> bool {
        false
    }

    /// Waits until somebody has tapped a button.
    pub async fn answer(&mut self) -> Answer {
        std::future::pending().await
    }
}
