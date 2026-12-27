//! Waking, unlocking and locking. See decision 6.

use serde::Deserialize;
use serde_json::json;
use tactotum_core::phone::Link;

use crate::{Code, CodeKind, Trouble, helper::Helper};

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
    /// The code was entered once, and the phone has stayed locked without saying why. It is not tried again, because
    /// it may have been refused.
    #[error("the phone has stayed locked, and does not say why")]
    Unclear,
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

/// What the helper tells about an attempt.
#[derive(Debug, Deserialize)]
struct Attempt {
    result: Word,
    wanted: Option<CodeKind>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Word {
    Open,
    WrongCode,
    NoCode,
    OtherKind,
    WaitFirst,
    NotReached,
    Unclear,
}

/// Wakes the phone and opens it. The code goes over the connection of the helper, apart from the words, and never
/// over a connection that others can listen to.
pub(crate) async fn unlock(helper: &Helper, link: Link, code: Option<&Code>) -> Result<(), Locked> {
    let sent = code.filter(|_| link != Link::WifiPlain);
    let kind = sent.map(Code::kind);
    let bytes = sent.map_or(&[] as &[u8], |code| code.expose().as_bytes());
    let answer = helper.ask_with("unlock", json!({ "kind": kind }), bytes).await;
    let (attempt, _): (Attempt, _) = answer.map_err(Trouble::from)?;
    judge(&attempt, code.map(Code::kind), sent.is_some())
}

fn judge(attempt: &Attempt, known: Option<CodeKind>, sent: bool) -> Result<(), Locked> {
    Err(match (attempt.result, attempt.wanted, known) {
        (Word::Open, ..) => return Ok(()),
        (Word::WrongCode, ..) => Locked::WrongCode,
        (Word::WaitFirst, ..) => Locked::WaitFirst,
        (Word::NoCode, _, Some(_)) if !sent => Locked::NotEncrypted,
        (Word::OtherKind, Some(wanted), Some(known)) => Locked::OtherKind { wanted, known },
        (Word::NoCode | Word::OtherKind, wanted, _) => Locked::NoCode { wanted },
        (Word::NotReached, ..) => Locked::NotReached,
        (Word::Unclear, ..) => Locked::Unclear,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(words: &str, known: Option<CodeKind>, sent: bool) -> Result<(), Locked> {
        judge(&serde_json::from_str(words).unwrap(), known, sent)
    }

    #[test]
    fn it_is_told_whether_a_wrong_code_has_cost_an_attempt() {
        let pin = Some(CodeKind::Pin);
        assert_eq!(after(r#"{"result":"open","wanted":null}"#, None, false), Ok(()));
        assert_eq!(after(r#"{"result":"wrong_code","wanted":"pin"}"#, pin, true), Err(Locked::WrongCode));
        assert_eq!(after(r#"{"result":"not_reached","wanted":null}"#, pin, true), Err(Locked::NotReached));
        // Who hears of the first may try again, who hears of the second must not.
        assert_eq!(after(r#"{"result":"unclear","wanted":"pattern"}"#, pin, true), Err(Locked::Unclear));
        let other = after(r#"{"result":"other_kind","wanted":"pattern"}"#, pin, true).unwrap_err();
        assert_eq!(other.to_string(), "the phone wants its pattern, and we know a PIN");
    }

    #[test]
    fn a_code_that_was_not_sent_is_not_called_missing() {
        let words = r#"{"result":"no_code","wanted":"pin"}"#;
        assert_eq!(after(words, Some(CodeKind::Pin), false), Err(Locked::NotEncrypted));
        assert_eq!(after(words, None, false).unwrap_err().to_string(), "the phone wants its PIN");
    }
}
