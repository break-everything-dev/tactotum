//! What can go wrong.

use std::io;

/// What can go wrong between us and a phone.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// There is no `adb` on this computer.
    #[error("the program adb is not installed")]
    NoProgram,
    /// The server does not answer and could not be started.
    #[error("the adb server does not answer: {0}")]
    Silent(String),
    /// The server knows no such phone.
    #[error("the phone is not connected")]
    NotConnected,
    /// The phone has not allowed this computer yet.
    #[error("the phone has not allowed this computer")]
    NotAllowed,
    /// The phone is known but does not answer.
    #[error("the phone does not answer")]
    Offline,
    /// Nobody listens on this socket of the phone, or the service was refused.
    #[error("the phone closed the connection")]
    Closed,
    /// The server or the phone said no, in its own words.
    #[error("{0}")]
    Refused(String),
    /// The other side does not speak as expected.
    #[error("the adb server said something unexpected: {0}")]
    Nonsense(String),
    /// It took too long.
    #[error("{0} took too long")]
    TooSlow(&'static str),
    /// The connection broke.
    #[error("the connection broke: {0}")]
    Io(#[from] io::Error),
}

impl Error {
    /// Understands the reason that comes with `FAIL`.
    pub(crate) fn from_reason(reason: String) -> Self {
        let has = |part: &str| reason.contains(part);
        if reason == "closed" {
            Self::Closed
        } else if has("not found") || has("no devices") {
            Self::NotConnected
        } else if has("unauthorized") || has("still authorizing") {
            Self::NotAllowed
        } else if has("offline") {
            Self::Offline
        } else {
            Self::Refused(reason)
        }
    }
}
