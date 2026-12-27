//! The steps of the invented runs.

use tactotum_core::run::{Source, Step};
use tactotum_core::screen::{Rect, Size};

use super::stories::Story;

/// One step. `took` is how long it took to decide and until the screen had settled, in milliseconds.
fn step(of: Story, number: u32, at_millis: u64, what: &str, why: &str, took: (u64, u64)) -> Step {
    let touched = of.moment(number).and_then(|moment| moment.touched);
    Step {
        number,
        at_millis,
        what: what.into(),
        why: Some(why.to_owned()).filter(|why| !why.is_empty()),
        source: if why.is_empty() { Source::Route } else { Source::Model },
        package: "com.example.lumen".into(),
        place: touched.map(Rect::centre),
        touched,
        screen: Size { width: 1080, height: 2400 },
        decided_millis: took.0,
        acted_millis: took.1,
        picture: true,
    }
}

pub fn lights() -> Vec<Step> {
    let of = Story::Lights;
    vec![
        step(of, 1, 300, "Opened Lumen", "", (12, 900)),
        step(of, 2, 1400, "Tapped “Kitchen”", "", (9, 600)),
        step(of, 3, 2600, "Switched on “Ceiling lamp”", "", (8, 700)),
        step(of, 4, 4400, "Saw that it is lit", "", (6, 300)),
    ]
}

pub fn weather() -> Vec<Step> {
    let of = Story::Weather;
    let rain = "The rain begins at four; before that there are only clouds.";
    vec![
        step(of, 1, 400, "Opened Skies", "", (14, 1100)),
        step(of, 2, 1900, "Read the forecast until tonight", rain, (2600, 200)),
        step(of, 3, 5200, "Opened the calendar", "", (11, 800)),
        step(of, 4, 6600, "Read today's page", "There are two entries, at 9:15 and at 14:00.", (2300, 100)),
    ]
}

pub fn garden() -> Vec<Step> {
    let of = Story::Garden;
    let update = "The picture says “Update required” and offers a button “Update”.";
    let again = "Sometimes such a notice goes away the second time.";
    let enough = "The notice is still there. Installing an update is not part of the task.";
    vec![
        step(of, 1, 700, "Opened Little Grove", "", (20, 4200)),
        step(of, 2, 6100, "Waited for the garden to appear", update, (3100, 5000)),
        step(of, 3, 16_000, "Went back and opened it again", again, (2800, 4600)),
        step(of, 4, 27_000, "Gave up", enough, (3300, 0)),
    ]
}

pub fn meter() -> Vec<Step> {
    let of = Story::Meter;
    let digits = "The camera shows five black digits. The red ones after them are not part of the reading.";
    vec![
        step(of, 1, 600, "Opened Meterbook", "", (40, 900)),
        step(of, 2, 2100, "Tapped “New reading”", "", (12, 700)),
        step(of, 3, 9800, "Wrote “04812” into “Cold water”", digits, (3900, 800)),
    ]
}

pub fn good_night() -> Vec<Step> {
    let of = Story::Night;
    vec![
        step(of, 1, 500, "Opened Chatter", "", (30, 700)),
        step(of, 2, 1900, "Tapped “Alex”", "", (10, 500)),
        step(of, 3, 5400, "Wrote “Good night, sleep well!”", "Nobody has said good night yet.", (2100, 400)),
    ]
}
