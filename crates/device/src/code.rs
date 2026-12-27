//! The code that unlocks a phone, for as short as possible.

use std::fmt;

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

/// What unlocks a phone. Wipes itself when it is dropped and does not show what it holds.
#[derive(Clone, PartialEq, Eq)]
pub struct Code {
    kind: Kind,
    secret: Zeroizing<String>,
}

/// Which kind of code it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Digits.
    Pin,
    /// Anything that can be typed.
    Password,
    /// Dots that are joined with a finger.
    Pattern,
}

/// Why something cannot be a code. Says nothing about what was given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BadCode {
    /// A PIN is at least four digits.
    #[error("a PIN has at least four digits and nothing else")]
    Pin,
    /// A password is at least four characters.
    #[error("a password has at least four characters")]
    Password,
    /// A pattern joins at least four of nine dots, each of them once.
    #[error("a pattern joins at least four of the dots 1 to 9, each of them once")]
    Pattern,
}

impl Code {
    /// Digits.
    pub fn pin(digits: impl Into<String>) -> Result<Self, BadCode> {
        let secret = Zeroizing::new(digits.into());
        let fits = secret.len() >= 4 && secret.bytes().all(|digit| digit.is_ascii_digit());
        fits.then_some(Self { kind: Kind::Pin, secret }).ok_or(BadCode::Pin)
    }

    /// Anything that can be typed.
    pub fn password(text: impl Into<String>) -> Result<Self, BadCode> {
        let secret = Zeroizing::new(text.into());
        let fits = secret.chars().count() >= 4 && !secret.chars().any(char::is_control);
        fits.then_some(Self { kind: Kind::Password, secret }).ok_or(BadCode::Password)
    }

    /// The dots in order, counted from 1 in the upper left corner, row by row: `1478`.
    pub fn pattern(dots: impl Into<String>) -> Result<Self, BadCode> {
        let secret = Zeroizing::new(dots.into());
        let mut seen = [false; 9];
        let each_once = secret.bytes().all(|dot| {
            matches!(dot, b'1'..=b'9') && !std::mem::replace(&mut seen[usize::from(dot - b'1')], true)
        });
        (each_once && secret.len() >= 4)
            .then_some(Self { kind: Kind::Pattern, secret })
            .ok_or(BadCode::Pattern)
    }

    /// Which kind it is.
    pub const fn kind(&self) -> Kind {
        self.kind
    }

    /// The code itself, for the way to the phone and for nothing else.
    pub(crate) fn expose(&self) -> &str {
        &self.secret
    }
}

impl fmt::Debug for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Code({:?}, …)", self.kind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_does_not_show_itself() {
        let code = Code::pin("271828").unwrap();
        assert_eq!(format!("{code:?}"), "Code(Pin, …)");
        assert_eq!(code.expose(), "271828");
    }

    #[test]
    fn what_cannot_be_a_code_is_refused_before_it_costs_an_attempt() {
        assert_eq!(Code::pin("12 34"), Err(BadCode::Pin));
        assert_eq!(Code::pin("123"), Err(BadCode::Pin));
        assert_eq!(Code::password("abc"), Err(BadCode::Password));
        assert_eq!(Code::password("ab\ncd"), Err(BadCode::Password));
        for bad in ["123", "1123", "0123", "12345678910", "12x4"] {
            assert_eq!(Code::pattern(bad), Err(BadCode::Pattern), "{bad}");
        }
        assert!(Code::pattern("1478").is_ok());
        assert!(Code::password("pässword").is_ok());
    }
}
