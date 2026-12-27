//! What the owner finds when they come back: what went wrong, what was left out, and when it goes on.

use std::time::Duration;

use jiff::ToSpan as _;
use tactotum_core::run::{Outcome, Run};
use tactotum_core::task::{Task, TaskId, WhenInUse};
use tactotum_protocol::{News, Reply, Request, Skip, Status};

use crate::tests::{House, done, lights, task};

async fn status(house: &House) -> Status {
    let Reply::Status(status) = house.ask(Request::Status).await else { panic!("no status") };
    *status
}

fn titles(runs: &[Run]) -> Vec<&str> {
    runs.iter().map(|run| run.title.as_str()).collect()
}

/// Something that the made-up model cannot do.
fn plants(when: &str) -> Task {
    task("Plants", when, "Water the plants.")
}

#[tokio::test(start_paused = true)]
async fn what_went_wrong_at_five_to_midnight_is_still_there_in_the_morning() {
    let mut house = House::new();
    house.save(plants("every day at 23:55")).await;
    house.save(lights("every day at 23:50")).await;
    let id = house.save(plants("")).await;
    assert!(done(&house.ended().await));
    let failed = house.ended().await;
    assert!(matches!(failed.outcome, Some(Outcome::Failed(_))), "{failed:?}");
    tokio::time::sleep(Duration::from_hours(8)).await;
    // Not even a restart makes it good.
    house.restart();
    assert_eq!(titles(&status(&house).await.attention), ["Plants"]);

    house.run_now(&id).await;
    let told = house.hear(|news| if let News::Attention(runs) = news { Some(runs) } else { None }).await;
    assert_eq!(told.len(), 2);
    house.ask(Request::Seen { run: Some(failed.id.clone()) }).await;
    let left = status(&house).await.attention;
    assert!(left.len() == 1 && left[0].id != failed.id, "{left:?}");
    house.ask(Request::Seen { run: None }).await;
    assert_eq!(titles(&status(&house).await.attention), Vec::<&str>::new());
}

#[tokio::test(start_paused = true)]
async fn what_its_owner_has_wanted_is_nothing_that_went_wrong() {
    let mut house = House::new();
    house.save(Task { in_use: WhenInUse::Skip, ..lights("every day at 19:30") }).await;
    tokio::time::sleep(Duration::from_secs(29 * 60 + 50)).await;
    house.phones.in_hand().finger();
    assert!(matches!(house.ended().await.outcome, Some(Outcome::Skipped(_))));
    let id = house.save(lights("")).await;
    let run = house.run_now(&id).await;
    house.busy_with("Asking").await;
    house.ask(Request::Stop { run }).await;
    assert!(matches!(house.ended().await.outcome, Some(Outcome::Stopped(_))));
    assert_eq!(titles(&status(&house).await.attention), Vec::<&str>::new());
}

#[tokio::test(start_paused = true)]
async fn a_no_is_no_failure_and_how_it_ended_can_be_seen() {
    let mut house = House::new();
    let id = house.save(task("Greeting", "", "Open Chatter and send Robin a good morning.")).await;
    for yes in [false, true] {
        let run = house.run_now(&id).await;
        house.hear(|news| if let News::Asks(_) = news { Some(()) } else { None }).await;
        house.ask(Request::Answer { run: run.clone(), yes }).await;
        let ended = house.ended().await;
        if yes {
            assert!(done(&ended), "{ended:?}");
        } else {
            assert!(matches!(ended.outcome, Some(Outcome::Declined(_))), "{ended:?}");
        }
        assert_eq!(titles(&status(&house).await.attention), Vec::<&str>::new());
        let Reply::Run(card) = house.ask(Request::Run { run: run.clone() }).await else { panic!("no card") };
        assert!(card.end_picture);
        let Reply::Picture { jpeg } = house.ask(Request::StepPicture { run, step: 0 }).await else {
            panic!()
        };
        assert_ne!(jpeg, "");
    }
}

#[tokio::test(start_paused = true)]
async fn the_evening_that_was_pressed_is_left_out_also_after_a_restart() {
    let mut house = House::new();
    let id = house.save(lights("every day at 19:30")).await;
    let Reply::Upcoming(due) = house.ask(Request::Upcoming { days: 3 }).await else { panic!("nothing due") };
    house.ask(Request::Skip { task: id.clone(), how: Skip::At(due[1].at) }).await;
    let wrong = Request::Skip { task: id.clone(), how: Skip::At(due[1].at + 1.minute()) };
    assert!(house.try_ask(wrong).await.unwrap_err().what.contains("not due at that time"));
    house.restart();
    for day in ["27 19:30", "29 19:30"] {
        let run = house.ended().await;
        assert_eq!(house.time(run.started), day);
    }
    let today = Request::Skip { task: id, how: Skip::Today };
    let nothing = house.try_ask(today).await.unwrap_err();
    assert!(nothing.what.contains("not due any more today"), "{nothing}");
}

#[tokio::test(start_paused = true)]
async fn a_pause_says_until_when_and_ends_by_itself() {
    let mut house = House::new();
    house.save(lights("every day at 19:30")).await;
    let until = house.desk.now() + 61.hours();
    house.ask(Request::Pause { paused: true, until: Some(until) }).await;
    house.restart();
    let now = status(&house).await;
    assert!(now.paused && now.paused_until == Some(until));
    // It ends on the 30th at 8 in the morning.
    let run = house.ended().await;
    assert_eq!(house.time(run.started), "30 19:30");
    let now = status(&house).await;
    assert!(!now.paused && now.paused_until.is_none());
    assert!(
        house.try_ask(Request::Pause { paused: true, until: Some(until) }).await.is_err(),
        "that is over"
    );
}

#[tokio::test(start_paused = true)]
async fn a_time_in_the_middle_of_a_wish_is_found() {
    let house = House::new();
    let read = async |text: &str| {
        let Reply::Wish(wish) = house.ask(Request::ReadWish { text: text.into() }).await else { panic!() };
        (wish.instructions, wish.when, wish.reading.plain, wish.reading.next.len())
    };
    assert_eq!(
        read("Turn off the lamps every weekday at 22:30").await,
        ("Turn off the lamps".into(), "every weekday at 22:30".into(), "Every weekday at 22:30".into(), 5)
    );
    let nothing = ("Set an alarm at 7:30".into(), String::new(), String::new(), 0);
    assert_eq!(read("Set an alarm at 7:30").await, nothing);
}

#[tokio::test(start_paused = true)]
async fn what_counts_from_today_is_written_down_so_that_it_means_the_same_tomorrow() {
    let mut house = House::new();
    let kept = async |house: &House, when: &str| {
        let id = house.save(lights(when)).await;
        house.desk.task(&id).unwrap().file.task
    };
    assert_eq!(kept(&house, "every day at 7:30 pm").await.when, "every day at 7:30 pm", "nothing to do");
    assert_eq!(
        kept(&house, "every other tuesday at noon").await.when,
        "Every other Tuesday at 12:00, from 29 December 2026"
    );
    let soon = kept(&house, "in 3 minutes").await;
    assert_eq!(soon.when, "On 27 December 2026 at 19:03");
    house.ended().await;
    let Reply::Reading(reading) = house.ask(Request::ReadSchedule { when: soon.when }).await else {
        panic!("no reading")
    };
    assert!(reading.next.is_empty(), "it is over: {reading:?}");
}

#[tokio::test(start_paused = true)]
async fn a_schedule_that_was_written_by_hand_still_counts_from_the_day_on_which_it_was_written() {
    let house = House::new();
    let file = house.home().join("tasks/by-hand.md");
    std::fs::write(&file, "---\nwhen: in 3 days at 9:00\n---\nOpen Gems.\n").unwrap();
    // 26 December 2026, 11:00 in Paris.
    let yesterday = std::time::UNIX_EPOCH + Duration::from_secs(1_798_279_200);
    std::fs::File::options().write(true).open(&file).unwrap().set_modified(yesterday).unwrap();
    house.desk.read_tasks().unwrap();
    let id = TaskId("by-hand".into());
    let next = || house.desk.task_card(&house.desk.task(&id).unwrap()).unwrap().reading.next;
    assert_eq!(next(), ["2026-12-29T08:00:00Z".parse().unwrap()]);
    house.ask(Request::Later { task: id.clone(), minutes: Some(30) }).await;
    let later = next();
    assert_eq!(later, ["2026-12-29T08:30:00Z".parse().unwrap()]);
    tokio::time::sleep(Duration::from_hours(24)).await;
    let task = house.desk.task(&id).unwrap().file.task;
    house.save(Task { title: "Gems".into(), ..task }).await;
    assert_eq!(next(), later, "another title is no other schedule");
}
