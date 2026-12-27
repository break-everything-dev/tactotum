use jiff::ToSpan as _;

use super::*;

const RULES: Rules = Rules { notice: SignedDuration::from_mins(5), late: SignedDuration::from_mins(120) };

/// A laptop whose time passes only when it is told to.
struct Laptop {
    agenda: Agenda,
    now: Timestamp,
    zone: TimeZone,
    /// What has happened, with the time on the clock at the wall.
    log: Vec<String>,
}

impl Laptop {
    fn new(zone: &str, now: &str) -> Self {
        let zone = TimeZone::get(zone).unwrap();
        let now = now.parse::<jiff::civil::DateTime>().unwrap();
        let now = zone.to_ambiguous_timestamp(now).compatible().unwrap();
        Self { agenda: Agenda::default(), now, zone, log: Vec::new() }
    }

    fn with(mut self, task: &str, when: &str) -> Self {
        let schedule = tactotum_core::schedule::read(when, self.zone.to_datetime(self.now)).unwrap().schedule;
        self.agenda.put(TaskId(task.into()), task.into(), schedule, Marks::new(when, self.now));
        self
    }

    fn look(&mut self) {
        if let Some(over) = self.agenda.pause_is_over(self.now) {
            self.agenda.resume(over);
        }
        for event in self.agenda.poll(self.now, &self.zone, RULES) {
            let clock = self.zone.to_datetime(self.now).strftime("%d %H:%M");
            self.log.push(match event {
                Event::Soon(due) => format!("{clock} soon {}", due.task.0),
                Event::Start { due, late: false } => format!("{clock} start {}", due.task.0),
                Event::Start { due, late: true } => format!("{clock} late {}", due.task.0),
                Event::Missed(due) => format!("{clock} missed {}", due.task.0),
            });
        }
    }

    /// Time passes, and the laptop looks at the clock whenever it wants to be woken.
    fn pass(&mut self, span: jiff::Span) -> &mut Self {
        let end = self.now.to_zoned_datetime(self.zone.clone()).checked_add(span).unwrap().timestamp();
        self.look();
        while let Some(next) = self.agenda.next_poll(&self.zone, RULES).filter(|&next| next <= end) {
            self.now = self.now.max(next);
            self.look();
        }
        self.now = end;
        self
    }

    /// The laptop is asleep: time passes and nobody looks.
    fn sleep(&mut self, span: jiff::Span) -> &mut Self {
        self.now = self.now.to_zoned_datetime(self.zone.clone()).checked_add(span).unwrap().timestamp();
        self.look();
        self
    }

    /// The service ends and starts again with what was written down.
    fn restart(&mut self) -> &mut Self {
        let old = std::mem::take(&mut self.agenda);
        for (task, entry) in old.entries {
            self.agenda.put(task, entry.title, entry.schedule, entry.marks);
        }
        self
    }

    fn lights(&mut self) -> (&mut Agenda, TaskId) {
        (&mut self.agenda, TaskId("lights".into()))
    }
}

#[test]
fn a_notice_comes_first_and_then_the_task() {
    let mut laptop = Laptop::new("Europe/Paris", "2026-12-27T10:00").with("lights", "every day at 19:30");
    laptop.pass(2.days());
    assert_eq!(
        laptop.log,
        ["27 19:25 soon lights", "27 19:30 start lights", "28 19:25 soon lights", "28 19:30 start lights"]
    );
}

#[test]
fn a_short_sleep_is_made_up_for_and_a_long_one_is_not() {
    let mut laptop = Laptop::new("Europe/Paris", "2026-12-27T19:00").with("lights", "every day at 19:30");
    laptop.sleep(1.hour()).sleep(23.hours().minutes(29)).pass(1.minute());
    assert_eq!(laptop.log[..], ["27 20:00 late lights", "28 19:29 soon lights", "28 19:30 start lights"]);
    laptop.log.clear();
    laptop.sleep(4.days());
    assert_eq!(
        laptop.log,
        ["01 19:30 start lights"],
        "four days are one run, and the last of them is on time"
    );
    laptop.log.clear();
    laptop.sleep(1.day().hours(5));
    assert_eq!(laptop.log, ["03 00:30 missed lights"]);
}

#[test]
fn nothing_happens_twice_after_a_restart_or_when_the_clock_is_set_back() {
    let mut laptop = Laptop::new("Europe/Paris", "2026-12-27T19:29").with("lights", "every day at 19:30");
    laptop.pass(1.minute()).restart().pass(1.minute());
    laptop.sleep((-20).minutes()).pass(1.hour());
    assert_eq!(laptop.log, ["27 19:29 soon lights", "27 19:30 start lights"]);
}

#[test]
fn a_clock_that_was_years_ahead_does_not_silence_a_task_for_years() {
    let mut laptop = Laptop::new("Europe/Paris", "2036-12-27T19:29").with("lights", "every day at 19:30");
    laptop.pass(1.minute());
    laptop.log.clear();
    laptop.sleep((-10).years()).pass(1.day());
    assert_eq!(laptop.log, ["28 19:25 soon lights", "28 19:30 start lights"]);
}

#[test]
fn it_goes_by_the_clock_on_the_wall_when_the_clocks_change() {
    // On 28 March 2027 there is no 2:30 in Paris, and on 31 October there are two.
    let mut spring = Laptop::new("Europe/Paris", "2027-03-27T12:00").with("lights", "every day at 2:30");
    spring.pass(2.days());
    let starts = |laptop: &Laptop| -> Vec<String> {
        laptop.log.iter().filter(|line| line.contains("start")).map(|line| line[..8].to_owned()).collect()
    };
    assert_eq!(starts(&spring), ["28 03:30", "29 02:30"]);
    let mut autumn = Laptop::new("Europe/Paris", "2027-10-30T12:00").with("lights", "every day at 2:30");
    autumn.pass(2.days());
    assert_eq!(starts(&autumn), ["31 02:30", "01 02:30"]);
}

#[test]
fn a_laptop_that_travels_goes_by_the_new_time() {
    let mut laptop = Laptop::new("Europe/Paris", "2026-12-27T12:00").with("lights", "every day at 19:30");
    laptop.zone = TimeZone::get("America/New_York").unwrap();
    laptop.pass(1.day());
    assert_eq!(laptop.log, ["27 19:25 soon lights", "27 19:30 start lights"]);
}

#[test]
fn skipping_leaves_out_what_was_said_and_no_more() {
    let mut laptop =
        Laptop::new("Europe/Paris", "2026-12-27T10:00").with("lights", "every day at 12:00 and 19:30");
    let (now, zone) = (laptop.now, laptop.zone.clone());
    let (agenda, lights) = laptop.lights();
    assert_eq!(agenda.skip(&lights, Skip::Today, now, &zone), Ok(()));
    let skipped: Vec<bool> =
        agenda.upcoming(now + 48.hours(), &zone, 9).iter().map(|due| due.skipped).collect();
    assert_eq!(skipped, [true, true, false, false]);
    laptop.pass(1.day().hours(3));
    assert_eq!(laptop.log, ["28 11:55 soon lights", "28 12:00 start lights"]);

    laptop.log.clear();
    let now = laptop.now;
    let (agenda, lights) = laptop.lights();
    agenda.skip(&lights, Skip::Next(3), now, &zone).unwrap();
    laptop.pass(1.day()).restart().pass(1.day());
    assert_eq!(laptop.log, ["30 11:55 soon lights", "30 12:00 start lights"]);
}

#[test]
fn a_skip_can_be_taken_back() {
    let mut laptop = Laptop::new("Europe/Paris", "2026-12-27T10:00").with("lights", "every day at 19:30");
    let (now, zone) = (laptop.now, laptop.zone.clone());
    let (agenda, lights) = laptop.lights();
    agenda.skip(&lights, Skip::Next(2), now, &zone).unwrap();
    agenda.unskip(&lights, None, &zone).unwrap();
    laptop.pass(12.hours());
    assert_eq!(laptop.log, ["27 19:25 soon lights", "27 19:30 start lights"]);
}

#[test]
fn later_moves_one_time_and_tells_again() {
    let mut laptop = Laptop::new("Europe/Paris", "2026-12-27T19:26").with("lights", "every day at 19:30");
    laptop.look();
    let (now, zone) = (laptop.now, laptop.zone.clone());
    let (agenda, lights) = laptop.lights();
    agenda.later(&lights, SignedDuration::from_mins(15), now, &zone);
    let due = &agenda.upcoming(now + 20.hours(), &zone, 9)[0];
    assert_eq!(due.at, now + 19.minutes());
    assert_eq!(due.moved_from, Some(now + 4.minutes()));
    laptop.restart().pass(1.day());
    assert_eq!(
        laptop.log,
        ["27 19:26 soon lights", "27 19:40 soon lights", "27 19:45 start lights", "28 19:25 soon lights"]
    );
}

#[test]
fn a_task_knows_when_it_will_really_start() {
    let mut laptop = Laptop::new("Europe/Paris", "2026-12-27T19:00").with("lights", "every day at 19:30");
    let (now, zone) = (laptop.now, laptop.zone.clone());
    let (agenda, lights) = laptop.lights();
    let times = |agenda: &Agenda| -> Vec<String> {
        let times = agenda.times(&lights, &zone, 2).unwrap();
        times.iter().map(|&at| zone.to_datetime(at).strftime("%d %H:%M").to_string()).collect()
    };
    assert_eq!(times(agenda), ["27 19:30", "28 19:30"]);
    agenda.skip(&lights, Skip::Next(2), now, &zone).unwrap();
    assert_eq!(times(agenda), ["29 19:30", "30 19:30"]);
    agenda.later(&lights, SignedDuration::from_mins(20), now, &zone);
    assert_eq!(times(agenda), ["27 19:50", "28 19:30"]);
    assert_eq!(agenda.times(&TaskId("other".into()), &zone, 2), None);
}

#[test]
fn starting_by_hand_shortly_before_replaces_the_run_that_was_planned() {
    let mut laptop = Laptop::new("Europe/Paris", "2026-12-27T19:00").with("lights", "every day at 19:30");
    let zone = laptop.zone.clone();
    let (agenda, lights) = laptop.lights();
    assert!(!agenda.started_by_hand(&lights, &zone), "half an hour before is something else");
    laptop.pass(27.minutes());
    let (agenda, lights) = laptop.lights();
    assert!(agenda.started_by_hand(&lights, &zone));
    laptop.pass(1.hour());
    assert_eq!(laptop.log, ["27 19:25 soon lights"]);
}

#[test]
fn what_is_due_all_the_time_is_not_announced() {
    let mut laptop = Laptop::new("Europe/Paris", "2026-12-27T10:00").with("lights", "every 20 minutes");
    laptop.pass(1.hour());
    assert_eq!(laptop.log, ["27 10:20 start lights", "27 10:40 start lights", "27 11:00 start lights"]);
}

#[test]
fn nothing_starts_during_a_pause_and_nothing_is_made_up_for_afterwards() {
    let mut laptop = Laptop::new("Europe/Paris", "2026-12-27T19:00").with("lights", "every day at 19:30");
    laptop.agenda.pause(Pause { until: None });
    laptop.pass(1.hour());
    assert_eq!(laptop.log, Vec::<String>::new());
    let now = laptop.now;
    assert_eq!(laptop.agenda.resume(now).len(), 1);
    laptop.pass(1.day());
    assert_eq!(laptop.log, ["28 19:25 soon lights", "28 19:30 start lights"]);
}

fn upcoming(laptop: &Laptop, days: i64) -> Vec<String> {
    let until = laptop.now + SignedDuration::from_hours(24 * days);
    let due = laptop.agenda.upcoming(until, &laptop.zone, 20);
    let line = |due: Due| {
        let at = laptop.zone.to_datetime(due.at).strftime("%d %H:%M").to_string();
        if due.skipped { format!("{at} out") } else { at }
    };
    due.into_iter().map(line).collect()
}

fn at(laptop: &Laptop, text: &str) -> Timestamp {
    let time = text.parse::<jiff::civil::DateTime>().unwrap();
    laptop.zone.to_ambiguous_timestamp(time).compatible().unwrap()
}

/// Somebody presses "leave out" on a row, and means that row.
#[test]
fn leaving_out_one_time_leaves_out_that_one() {
    let mut laptop = Laptop::new("Europe/Paris", "2026-12-27T19:00").with("lights", "every day at 19:30");
    let (now, tomorrow) = (laptop.now, at(&laptop, "2026-12-28T19:30"));
    let (zone, lights) = (laptop.zone.clone(), TaskId("lights".into()));
    laptop.agenda.skip(&lights, Skip::At(tomorrow), now, &zone).unwrap();
    assert_eq!(upcoming(&laptop, 3), ["27 19:30", "28 19:30 out", "29 19:30"]);
    let wrong = at(&laptop, "2026-12-28T19:31");
    assert_eq!(laptop.agenda.skip(&lights, Skip::At(wrong), now, &zone), Err(NoSuchTime::NotDue));
    laptop.restart().pass(3.days());
    assert_eq!(
        laptop.log,
        ["27 19:25 soon lights", "27 19:30 start lights", "29 19:25 soon lights", "29 19:30 start lights"]
    );
    assert!(laptop.agenda.marks(&lights).unwrap().skip_at.is_empty(), "what is over is forgotten");
}

#[test]
fn a_time_that_was_put_off_can_be_left_out_too() {
    let mut laptop = Laptop::new("Europe/Paris", "2026-12-27T19:00").with("lights", "every day at 19:30");
    let (now, zone, lights) = (laptop.now, laptop.zone.clone(), TaskId("lights".into()));
    let to = laptop.agenda.later(&lights, SignedDuration::from_mins(45), now, &zone).unwrap();
    laptop.agenda.skip(&lights, Skip::At(to), now, &zone).unwrap();
    assert_eq!(upcoming(&laptop, 2), ["27 19:30 out", "28 19:30"]);
}

#[test]
fn one_of_several_that_were_left_out_can_be_put_back() {
    let mut laptop = Laptop::new("Europe/Paris", "2026-12-27T19:00").with("lights", "every day at 19:30");
    let (now, zone, lights) = (laptop.now, laptop.zone.clone(), TaskId("lights".into()));
    laptop.agenda.skip(&lights, Skip::Next(3), now, &zone).unwrap();
    laptop.agenda.unskip(&lights, Some(at(&laptop, "2026-12-28T19:30")), &zone).unwrap();
    assert_eq!(upcoming(&laptop, 4), ["27 19:30 out", "28 19:30", "29 19:30 out", "30 19:30"]);
}

#[test]
fn today_means_today() {
    let mut laptop = Laptop::new("Europe/Paris", "2026-12-27T20:00").with("lights", "every day at 19:30");
    let (now, zone, lights) = (laptop.now, laptop.zone.clone(), TaskId("lights".into()));
    assert_eq!(laptop.agenda.skip(&lights, Skip::Today, now, &zone), Err(NoSuchTime::NotDue));
    assert_eq!(upcoming(&laptop, 1), ["28 19:30"]);
}

#[test]
fn a_pause_for_the_holidays_ends_by_itself() {
    let mut laptop = Laptop::new("Europe/Paris", "2026-12-27T19:00").with("lights", "every day at 19:30");
    let (zone, lights) = (laptop.zone.clone(), TaskId("lights".into()));
    let back = at(&laptop, "2026-12-29T19:30");
    laptop.agenda.pause(Pause { until: Some(back) });
    assert_eq!(upcoming(&laptop, 4), ["27 19:30 out", "28 19:30 out", "29 19:30", "30 19:30"]);
    let first = at(&laptop, "2026-12-27T19:30");
    assert_eq!(laptop.agenda.unskip(&lights, Some(first), &zone), Err(NoSuchTime::Paused));
    laptop.pass(jiff::Span::new().hours(72).minutes(26));
    // What is due when it ends is not over yet. For its notice it is too late.
    assert_eq!(laptop.log, ["29 19:30 start lights", "30 19:25 soon lights"]);
}
