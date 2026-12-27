//! When things are due, also on days on which clocks and calendars do odd things.

use jiff::civil::date;
use jiff::tz::TimeZone;

use super::super::read;

/// The next times after `from`, on the clock at the wall, for something that was said then.
fn next(when: &str, zone: &str, from: &str, count: usize) -> Vec<String> {
    let zone = TimeZone::get(zone).unwrap();
    let from: jiff::civil::DateTime = from.parse().unwrap();
    let schedule = read(when, from).unwrap().schedule;
    let after = zone.to_ambiguous_timestamp(from).compatible().unwrap();
    let moments: Vec<_> = schedule.after(after, &zone).take(count).collect();
    assert!(moments.is_sorted_by(|one, next| one < next), "{when}: {moments:?}");
    moments.into_iter().map(|at| zone.to_datetime(at).strftime("%Y-%m-%d %H:%M").to_string()).collect()
}

#[test]
fn a_time_that_the_clocks_jump_over_comes_an_hour_later() {
    // Paris, 28 March 2027: after 1:59 comes 3:00.
    assert_eq!(
        next("every day at 2:30", "Europe/Paris", "2027-03-27T00:00", 3),
        ["2027-03-27 02:30", "2027-03-28 03:30", "2027-03-29 02:30"]
    );
    // Together with one that is there anyway, it is only one.
    assert_eq!(
        next("every day at 2:30 and 3:30", "Europe/Paris", "2027-03-28T00:00", 2),
        ["2027-03-28 03:30", "2027-03-29 02:30"]
    );
    // Something that comes again and again just goes on.
    assert_eq!(
        next("every 45 minutes", "Europe/Paris", "2027-03-28T01:00", 3),
        ["2027-03-28 01:30", "2027-03-28 03:00", "2027-03-28 03:45"]
    );
}

#[test]
fn a_time_that_comes_twice_counts_once() {
    // Paris, 31 October 2027: after 2:59 comes 2:00.
    assert_eq!(
        next("every day at 2:30", "Europe/Paris", "2027-10-31T00:00", 2),
        ["2027-10-31 02:30", "2027-11-01 02:30"]
    );
    assert_eq!(
        next("every 30 minutes", "Europe/Paris", "2027-10-31T01:45", 5),
        ["2027-10-31 02:00", "2027-10-31 02:30", "2027-10-31 02:00", "2027-10-31 02:30", "2027-10-31 03:00"],
        "a lamp that is checked every half hour is not left alone for an hour and a half"
    );
    assert_eq!(
        next("every 2 hours", "Europe/Paris", "2027-10-31T01:00", 2),
        ["2027-10-31 02:00", "2027-10-31 04:00"]
    );
}

#[test]
fn a_day_that_begins_an_hour_late_has_its_midnight() {
    // In Santiago the clocks jump from 23:59 to 1:00.
    assert_eq!(
        next("every day at midnight", "America/Santiago", "2027-09-04T12:00", 2),
        ["2027-09-05 01:00", "2027-09-06 00:00"]
    );
}

#[test]
fn a_day_that_an_island_has_left_out_is_no_trouble() {
    // Samoa had no 30 December 2011.
    let days = next("every day at 9:00", "Pacific/Apia", "2011-12-29T00:00", 3);
    assert_eq!((days[0].as_str(), days.len()), ("2011-12-29 09:00", 3));
    assert_eq!(days.last().map(String::as_str), Some("2012-01-01 09:00"));
}

#[test]
fn months_without_such_a_day_are_left_out() {
    assert_eq!(
        next("on the 31st at 9am", "UTC", "2027-01-31T10:00", 3),
        ["2027-03-31 09:00", "2027-05-31 09:00", "2027-07-31 09:00"]
    );
    assert_eq!(
        next("on the last day of the month at 9am", "UTC", "2028-01-31T10:00", 2),
        ["2028-02-29 09:00", "2028-03-31 09:00"]
    );
    assert_eq!(
        next("on the fifth Friday of the month at 9am", "UTC", "2027-01-30T10:00", 2),
        ["2027-04-30 09:00", "2027-07-30 09:00"]
    );
    assert_eq!(
        next("every 29 February at 9am", "UTC", "2096-01-01T00:00", 3),
        ["2096-02-29 09:00", "2104-02-29 09:00", "2108-02-29 09:00"],
        "2100 is no leap year"
    );
}

#[test]
fn rhythms_are_counted_from_their_beginning() {
    assert_eq!(
        next("every other Tuesday at noon", "UTC", "2026-12-27T10:00", 3),
        ["2026-12-29 12:00", "2027-01-12 12:00", "2027-01-26 12:00"]
    );
    assert_eq!(
        next("every 2 weeks on Monday and Friday at 9:00", "UTC", "2026-12-30T10:00", 4),
        ["2027-01-01 09:00", "2027-01-11 09:00", "2027-01-15 09:00", "2027-01-25 09:00"]
    );
    assert_eq!(
        next("every 3 days at 9:00", "UTC", "2027-02-26T08:00", 3),
        ["2027-02-26 09:00", "2027-03-01 09:00", "2027-03-04 09:00"]
    );
    // Whoever asks years later comes to the same days.
    let schedule = read("every 10 days at 9:00", date(2026, 1, 1).at(0, 0, 0, 0)).unwrap().schedule;
    let later = date(2031, 6, 1).at(0, 0, 0, 0).to_zoned_datetime(TimeZone::UTC).unwrap().timestamp();
    let first = TimeZone::UTC.to_datetime(schedule.after(later, &TimeZone::UTC).next().unwrap()).date();
    assert_eq!(first.duration_since(date(2026, 1, 1)).as_hours() / 24 % 10, 0);
}

#[test]
fn a_stretch_over_midnight_belongs_to_the_evening() {
    assert_eq!(
        next("every hour from 22:00 to 1:00 on Fridays", "UTC", "2027-01-01T21:00", 5),
        ["2027-01-01 22:00", "2027-01-01 23:00", "2027-01-02 00:00", "2027-01-02 01:00", "2027-01-08 22:00"]
    );
    // Also if one looks after midnight.
    assert_eq!(
        next("every hour from 22:00 to 1:00", "UTC", "2027-01-02T00:30", 2),
        ["2027-01-02 01:00", "2027-01-02 22:00"]
    );
}

#[test]
fn what_ends_ends() {
    assert_eq!(next("every day at 9:00 until 29 December 2026", "UTC", "2026-12-27T10:00", 9).len(), 2);
    assert_eq!(next("on 3 March 2027 at 10:00", "UTC", "2026-12-27T10:00", 9), ["2027-03-03 10:00"]);
    assert_eq!(next("on 3 March 2020 at 10:00", "UTC", "2026-12-27T10:00", 9), Vec::<String>::new());
}

#[test]
fn several_rules_take_turns() {
    assert_eq!(
        next("weekdays at 7:30; weekends at 9:00", "UTC", "2027-01-01T08:00", 3),
        ["2027-01-02 09:00", "2027-01-03 09:00", "2027-01-04 07:30"]
    );
}
