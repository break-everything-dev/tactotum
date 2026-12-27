//! What is true of every schedule, and of everything that anybody might type.

use jiff::civil::{Date, DateTime, Time, date};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan as _};
use proptest::collection::{btree_set, vec};
use proptest::prelude::*;

use super::super::*;

fn a_time() -> impl Strategy<Value = Time> {
    (0..24_i8, 0..60_i8).prop_map(|(hour, minute)| Time::constant(hour, minute, 0, 0))
}

fn a_date() -> impl Strategy<Value = Date> {
    (0..20_000_i64).prop_map(|days| date(2020, 1, 1).saturating_add(days.days()))
}

fn a_moment() -> impl Strategy<Value = DateTime> {
    (a_date(), a_time()).prop_map(|(date, time)| date.to_datetime(time))
}

fn weekdays() -> impl Strategy<Value = Weekdays> {
    (1..0b111_1111_u8).prop_map(|bits| {
        (0..7).filter(|day| bits & (1 << day) != 0).fold(Weekdays::NONE, |days, day| {
            days.and(Weekdays::one(jiff::civil::Weekday::from_monday_zero_offset(day).unwrap()))
        })
    })
}

fn months() -> impl Strategy<Value = Months> {
    let some = btree_set(1..=12_i8, 1..12);
    let some = some
        .prop_map(|months| months.into_iter().fold(Months::NONE, |all, month| all.and(Months::one(month))));
    prop_oneof![3 => Just(Months::ALL), 1 => some]
}

fn month_day() -> impl Strategy<Value = MonthDay> {
    let nth = prop_oneof![(1..=5_u8).prop_map(Nth::From), Just(Nth::Last)];
    let day =
        (0..7_i8).prop_map(|day| What::Day(jiff::civil::Weekday::from_monday_zero_offset(day).unwrap()));
    let what = prop_oneof![5 => day, 1 => Just(What::Working), 1 => Just(What::Weekend)];
    prop_oneof![
        5 => (1..=31_i8).prop_map(MonthDay::Day),
        1 => Just(MonthDay::Last),
        3 => (nth, what).prop_map(|(nth, what)| MonthDay::Nth(nth, what)),
    ]
}

fn times() -> impl Strategy<Value = Times> {
    let at = btree_set(a_time(), 1..5).prop_map(|times| Times::At(times.into_iter().collect()));
    let window =
        proptest::option::of((a_time(), a_time()).prop_filter("two times", |(first, last)| first != last));
    let every = (1..24 * 60_u16, window).prop_map(|(minutes, window)| Times::Every { minutes, window });
    prop_oneof![3 => at, 1 => every]
}

/// A rule as reading would make it: rhythms begin on one of their days, dates have no bounds.
fn a_rule() -> impl Strategy<Value = Rule> {
    let days = prop_oneof![
        2 => Just(Days::Every(1)),
        1 => (2..=366_u16).prop_map(Days::Every),
        3 => (weekdays(), prop_oneof![3 => Just(1), 1 => 2..=52_u16]).prop_map(|(on, every)| Days::Weekly { on, every }),
        3 => vec(month_day(), 1..5).prop_map(|mut days| {
            days.sort_by_key(|day| day.order());
            days.dedup();
            Days::Monthly(days)
        }),
        1 => btree_set(a_date(), 1..4).prop_map(|dates| Days::Dates(dates.into_iter().collect())),
    ];
    let bounds = (proptest::option::of(a_date()), proptest::option::of(0..2000_i64));
    (days, months(), times(), bounds).prop_map(|(days, months, times, (from, length))| {
        let mut rule = Rule { days, months, times, from, until: None };
        match &rule.days {
            Days::Dates(_) => {
                (rule.months, rule.from) = (Months::ALL, None);
                if matches!(rule.times, Times::Every { .. }) {
                    rule.times = Times::At(vec![Time::constant(9, 0, 0, 0)]);
                }
                return rule;
            }
            Days::Monthly(days) => {
                let there = |day: i8| rule.months.iter().any(|month| Date::new(2028, month, day).is_ok());
                let mut days = days.clone();
                days.retain(|day| !matches!(day, MonthDay::Day(day) if !there(*day)));
                rule.days = Days::Monthly(if days.is_empty() { vec![MonthDay::Last] } else { days });
            }
            Days::Every(2..) => rule.from = from.or(Some(date(2027, 1, 1))),
            Days::Weekly { on, every: 2.. } => {
                let from = from.unwrap_or(date(2027, 1, 1));
                rule.from = (0..7_i64)
                    .map(|ahead| from.saturating_add(ahead.days()))
                    .find(|day| on.contains(day.weekday()));
            }
            _ => {}
        }
        let begins = rule.from.unwrap_or(date(2027, 1, 1));
        rule.until = length.map(|length| begins.saturating_add(length.days()));
        rule
    })
}

fn a_schedule() -> impl Strategy<Value = Schedule> {
    vec(a_rule(), 1..4).prop_map(Schedule::new)
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::with_cases(1000) })]

    #[test]
    fn every_schedule_can_say_itself_and_is_understood(schedule in a_schedule(), now in a_moment()) {
        let sentence = schedule.to_string();
        // Three rules with many days are longer than what a person may type, and no person types them.
        prop_assume!(sentence.chars().count() <= LONGEST);
        let read = read(&sentence, now);
        prop_assert_eq!(read.map(|understood| understood.schedule), Ok(schedule.clone()), "{}", sentence);
        prop_assert_eq!(from_model(&sentence, now), Ok(schedule));
    }

    #[test]
    fn its_times_are_in_order_and_do_not_depend_on_when_one_looks(
        schedule in a_schedule(),
        start in a_moment(),
        zone in prop_oneof![Just("Europe/Paris"), Just("America/New_York"), Just("Australia/Lord_Howe"), Just("UTC")],
    ) {
        let zone = TimeZone::get(zone).unwrap();
        let start = zone.to_ambiguous_timestamp(start).compatible().unwrap();
        let moments: Vec<Timestamp> = schedule.after(start, &zone).take(12).collect();
        prop_assert!(moments.iter().all(|&at| at > start));
        prop_assert!(moments.is_sorted_by(|one, next| one < next), "{:?}", moments);
        // Whoever sleeps through the first few finds the same ones afterwards.
        if let [first, rest @ ..] = moments.as_slice() {
            let again: Vec<Timestamp> = schedule.after(*first, &zone).take(rest.len()).collect();
            prop_assert_eq!(again, rest);
        }
    }

    #[test]
    fn nothing_that_is_typed_breaks_it(text in "\\PC{0,60}", now in a_moment()) {
        if let Ok(understood) = read(&text, now) {
            prop_assert!(!understood.schedule.rules().is_empty());
        }
    }

    /// Words that mean something, in an order that means nothing. Whatever is made of them has to stand.
    #[test]
    fn whatever_is_understood_can_be_said_again(
        words in vec(
            prop::sample::select(vec![
                "every", "other", "day", "days", "week", "month", "quarter", "year", "monday", "fri", "weekdays",
                "weekend", "first", "last", "1st", "31st", "third", "of", "the", "at", "9", "7:30", "17", "pm", "am",
                "noon", "midnight", "and", ",", ";", "from", "to", "until", "between", "march", "2027", "february",
                "29", "2", "hour", "hours", "minutes", "45", "evening", "night", "tomorrow", "tonight", "next",
                "this", "in", "on", "for", "twice", "once", "a", "except", "half", "past", "quarter", "-", "3/4/2027",
            ]),
            1..10,
        ),
        now in a_moment(),
    ) {
        let text = words.join(" ");
        if let Ok(understood) = read(&text, now) {
            let sentence = understood.schedule.to_string();
            prop_assert_eq!(from_model(&sentence, now), Ok(understood.schedule), "{} -> {}", text, sentence);
        }
    }
}
