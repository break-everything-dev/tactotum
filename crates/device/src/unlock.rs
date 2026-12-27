//! Waking, unlocking and locking. See decision 6.

use crate::{CodeKind, Trouble};

/// Why the phone is still locked.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Locked {
    /// The phone did not take the code. It has been tried once and is not tried again.
    #[error("the phone did not accept the code")]
    WrongCode,
    /// The phone wants a code and we have none.
    #[error("the phone wants its {}", kind_name(*.wanted))]
    NoCode {
        /// What it wants, if that can be seen.
        wanted: Option<CodeKind>,
    },
    /// We have a PIN and it wants a pattern, for example. Nothing has been tried.
    #[error("the phone wants its {}, and we know a {}", kind_name(Some(*.wanted)), kind_name(Some(*.known)))]
    OtherKind {
        /// What it wants.
        wanted: CodeKind,
        /// What we have.
        known: CodeKind,
    },
    /// Too many wrong attempts were made before. Nothing has been tried.
    #[error("the phone does not accept any code for a while, after too many wrong ones")]
    WaitFirst,
    /// The connection is not encrypted. Nothing has been sent.
    #[error("the code is not sent over a Wi-Fi connection without encryption")]
    NotEncrypted,
    /// We did not get to the place where the code is entered. Nothing has been tried.
    #[error("the phone did not show where to enter the code")]
    NotReached,
    /// Something else went wrong.
    #[error(transparent)]
    Trouble(#[from] Trouble),
}

const fn kind_name(kind: Option<CodeKind>) -> &'static str {
    match kind {
        Some(CodeKind::Pin) => "PIN",
        Some(CodeKind::Password) => "password",
        Some(CodeKind::Pattern) => "pattern",
        None => "code",
    }
}
