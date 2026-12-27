//! What somebody writes about *when*, read while they write.
//!
//! The service reads the same words with the same code. Doing it here as well saves the way there and back at
//! every letter.

use tactotum_core::schedule;
use tactotum_protocol::Reading;

use super::time::Now;

/// So many of the next times are looked up.
const TIMES: usize = 5;

/// Whether a model could know what somebody means whom we do not understand.
pub fn is_worth_asking(when: &str, now: &Now) -> bool {
    schedule::read(when, now.wall()).is_err_and(|why| !why.hopeless)
}

/// What a schedule in plain English means now.
pub fn reading(when: &str, now: &Now) -> Reading {
    if when.trim().is_empty() {
        return Reading::default();
    }
    match schedule::read(when, now.wall()) {
        Ok(understood) => Reading {
            plain: understood.schedule.to_string(),
            next: understood.schedule.after(now.at, &now.zone).take(TIMES).collect(),
            notes: understood.notes,
            problem: None,
        },
        Err(why) => Reading { problem: Some(format!("{} {}", why.what, why.hint)), ..Reading::default() },
    }
}
