//! The time during which we use the phone: the screen stays on, and a finger on the glass ends it.

use tactotum_core::ports::PhoneError;

/// How the phone is to be treated during a run.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Work {
    /// Packages that the helper keeps its hands off, whatever it is told: see `Guard::packages`.
    pub out_of_bounds: Vec<String>,
    /// Keep the phone's own panel dark. The film and the pictures still show everything.
    pub dark: bool,
    /// Carry on if somebody touches the glass.
    pub despite_fingers: bool,
}

/// We are using the phone. Dropping it gives the phone back.
#[derive(Debug)]
pub struct Working {}

impl Working {
    /// Waits until somebody touches the glass. From then on, every gesture is refused with
    /// [`PhoneError::TakenOver`].
    pub async fn taken_over(&self) -> PhoneError {
        std::future::pending().await
    }

    /// Gives the phone back and waits until it has it.
    pub async fn end(self) {}
}
