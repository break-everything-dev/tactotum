use jiff::ToSpan as _;
use jiff::tz::TimeZone;
use tactotum_core::phone::PhoneId;
use tactotum_core::run::{Effort, RunId};
use tactotum_core::task::TaskId;
use tactotum_protocol::Question;

use super::*;

fn now() -> Now {
    Now { at: at("2026-12-27T11:32:20Z"), zone: TimeZone::UTC }
}

fn at(when: &str) -> Timestamp {
    when.parse().unwrap()
}

fn run(id: u32, clock: &str, outcome: Outcome) -> Run {
    let started = at(&format!("2026-12-27T{clock}:00Z"));
    Run {
        id: RunId(id.to_string()),
        task: Some(TaskId("a-task".into())),
        title: "A task".into(),
        instructions: String::new(),
        phone: PhoneId::default(),
        started,
        ended: Some(started + 14.seconds()),
        outcome: Some(outcome),
        effort: Effort::default(),
        film: false,
        models: Vec::new(),
    }
}

fn fine() -> Outcome {
    Outcome::Done("It is done.".into())
}

fn due(task: &str, when: &str) -> Due {
    Due { task: TaskId(task.into()), title: task.into(), at: at(when), skipped: false, moved_from: None }
}

fn known(runs: Vec<Run>, upcoming: Vec<Due>) -> Known {
    let some_task = tactotum_protocol::TaskCard {
        task: tactotum_protocol::just_once("Do it", None),
        reading: tactotum_protocol::Reading::default(),
        route: Vec::new(),
        last: None,
        usual_seconds: None,
        problem: None,
    };
    Known {
        now: now(),
        runs: Some(runs),
        upcoming: Some(upcoming),
        tasks: Some(vec![some_task]),
        ..Known::default()
    }
}

fn kinds(view: &View) -> Vec<&'static str> {
    view.rows.iter().map(|row| row.kind).collect()
}

#[test]
fn the_day_goes_from_the_morning_to_tomorrow() {
    let runs = vec![run(2, "11:02", fine()), run(1, "07:30", fine())];
    let due = vec![
        due("lights", "2026-12-27T19:00:00Z"),
        due("weather", "2026-12-28T07:30:00Z"),
        due("the day after", "2026-12-29T07:30:00Z"),
    ];
    let view = view(&known(runs, due), false);
    assert_eq!(kinds(&view), ["ran", "ran", "now", "due", "day", "due"]);
    assert_eq!(view.rows[0].time, "07:30");
    let line: Vec<_> = view.rows.iter().map(|row| (row.above, row.below)).collect();
    assert_eq!(line[0], ("none", "done"));
    assert_eq!(line[2], ("done", "ahead"), "the day has come as far as now");
    assert_eq!(line[5], ("ahead", "none"));
    assert_eq!(view.date, "Sunday, 27 December. Next, today at 19:00: lights");
}

#[test]
fn what_went_well_long_ago_is_folded_but_trouble_stays_in_sight() {
    let trouble = Outcome::Failed("The app was gone.".into());
    let mut runs: Vec<_> = (1..=8).map(|hour| run(hour, &format!("0{hour}:00"), fine())).collect();
    runs[2].outcome = Some(trouble);
    let known = known(runs, vec![]);
    let folded = view(&known, false);
    assert_eq!(kinds(&folded), ["earlier", "ran", "ran", "ran", "ran", "now"]);
    assert_eq!(folded.rows[0].title, "Four more, all as they should be");
    assert!(folded.rows[1].trouble);
    let all = view(&known, true);
    assert_eq!(all.rows.iter().filter(|row| row.kind == "ran").count(), 8);
}

#[test]
fn the_headline_says_what_matters_most() {
    let headline = |known: &Known| view(known, false).headline;
    let mut day = known(vec![], vec![due("lights", "2026-12-27T19:00:00Z")]);
    assert_eq!(headline(&day), "Nothing to do until 19:00.");
    day.runs = Some(vec![run(1, "07:30", fine())]);
    assert_eq!(headline(&day), "One thing done today.");
    day.runs.as_mut().unwrap().push(run(2, "08:00", Outcome::Failed(String::new())));
    day.runs.as_mut().unwrap().push(run(3, "08:30", fine()));
    assert_eq!(headline(&day), "Two things done today, one did not work.");
    day.live = vec![Live { run: run(4, "11:32", fine()), steps: vec![], busy: String::new() }];
    assert_eq!(headline(&day), "Working on “A task”.");
    day.questions =
        vec![Question { run: RunId("4".into()), what: "Tap “Send”.".into(), until: now().at }];
    assert_eq!(headline(&day), "One task is waiting for your answer.");
    assert_eq!(view(&day, false).questions[0].what, "May I tap “Send”?");
}

#[test]
fn what_was_put_off_or_left_out_says_so_and_only_the_next_one_counts_down() {
    let mut first = due("parcel", "2026-12-27T11:45:00Z");
    first.skipped = true;
    let mut second = due("lights", "2026-12-27T12:00:00Z");
    second.moved_from = Some(at("2026-12-27T11:45:00Z"));
    let view = view(&known(vec![], vec![first, second]), false);
    let [_, parcel, lights] = view.rows.as_slice() else { panic!("three rows: {:?}", view.rows) };
    assert!(parcel.off && !parcel.next);
    assert!(lights.next, "the next one is the next that will be done");
    assert_eq!(lights.how, "In 27 minutes. Put off from 11:45");
    assert!(view.date.contains("lights"));
}

#[test]
fn a_run_that_does_not_know_its_phone_yet_uses_the_one_that_is_there() {
    use tactotum_core::phone::{Link, Phone, Reach};
    let card = |id: &str, reach| tactotum_protocol::PhoneCard {
        phone: Phone {
            id: PhoneId(id.into()),
            name: String::new(),
            android: String::new(),
            api: 0,
            link: Link::Usb,
            reach,
        },
        has_code: false,
        showing: false,
        limits: Vec::new(),
    };
    let mut known = known(vec![], vec![]);
    known.phones = Some(vec![card("away", Reach::Silent), card("here", Reach::Ready)]);
    known.live = vec![Live { run: run(1, "11:32", fine()), steps: vec![], busy: String::new() }];
    assert_eq!(view(&known, false).rows[0].phone, "here");
}

#[test]
fn of_what_is_running_only_the_latest_steps_are_in_sight() {
    let step = |number| tactotum_core::run::Step {
        number,
        at_millis: 0,
        what: format!("Step {number}"),
        why: None,
        source: tactotum_core::run::Source::Route,
        package: String::new(),
        place: None,
        touched: None,
        screen: tactotum_core::screen::Size::default(),
        decided_millis: 0,
        acted_millis: 0,
        picture: false,
    };
    let live =
        Live { run: run(1, "11:32", fine()), steps: (1..=9).map(step).collect(), busy: "Waiting".into() };
    let rows = steps(&live);
    assert_eq!(rows.len(), STEPS + 1);
    assert_eq!(rows[0].what, "Step 5");
    assert!(rows[0].above, "something came before it");
    assert!(rows[STEPS].busy && !rows[STEPS].below);
}
