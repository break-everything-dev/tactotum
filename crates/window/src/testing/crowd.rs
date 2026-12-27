//! Sixty tasks, with titles that are too long, without a gap, or from right to left.

use jiff::ToSpan as _;
use tactotum_core::run::Outcome;

use super::made_up::{Maker, task};
use super::state::State;

const ODD: [(&str, &str); 5] = [
    (
        "Turn off everything that has been left on in the house, on the balcony and in the cellar, but not the \
         refrigerator",
        "every day at 23:55",
    ),
    ("Donaudampfschifffahrtsgesellschaftskapitänsmützenabzeichen", "on the first Monday of the month at 9"),
    ("إطفاء أنوار المطبخ", "every day at 23:30"),
    ("כיבוי האורות בסלון", "every day at 23:40"),
    ("明日の天気を確認する", "every weekday at 6:45"),
];

const ROOMS: [&str; 11] = [
    "attic",
    "bathroom",
    "bedroom",
    "cellar",
    "garage",
    "greenhouse",
    "hall",
    "nursery",
    "porch",
    "study",
    "workshop",
];

const CHORES: [(&str, u32); 5] = [
    ("Air the", 6),
    ("Heat the", 7),
    ("Check the lamp in the", 17),
    ("Close the blinds in the", 20),
    ("Switch off the", 23),
];

/// Adds them, and what was done of them today.
pub fn add(made: &Maker, state: &mut State) {
    for (place, (title, when)) in ODD.into_iter().enumerate() {
        state.tasks.push(made.card(task(&format!("odd-{place}"), title, when, title), &[], Some(20)));
    }
    for (place, room) in ROOMS.into_iter().cycle().take(47).enumerate() {
        let (verb, hour) = CHORES[place / ROOMS.len()];
        let title = format!("{verb} {room}");
        let when = format!("every day at {hour}:{:02}", place % ROOMS.len() * 5);
        let mut card = made.card(task(&format!("room-{place}"), &title, &when, &title), &[], Some(6));
        card.task.enabled = place % 7 != 3;
        state.tasks.push(card);
    }
    for (place, room) in (0_i64..).zip(ROOMS) {
        let at = made.today("06:00") + (place * 5).minutes();
        let outcome = if place == 4 {
            Outcome::NeedsYou("The app wants you to sign in again.".into())
        } else {
            Outcome::Done("Open for ten minutes.".into())
        };
        let (id, of) = (format!("08{place:02}x"), format!("room-{place}"));
        state.runs.push(Maker::run(&id, Some(&of), &format!("Air the {room}"), at, 6, outcome));
    }
}
