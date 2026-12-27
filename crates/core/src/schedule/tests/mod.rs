//! What people write, and what they are told if it makes no sense.

mod moments;
mod properties;

use jiff::civil::{DateTime, date};

use super::*;

/// A Sunday morning.
fn now() -> DateTime {
    date(2026, 12, 27).at(10, 20, 0, 0)
}

fn said(text: &str) -> String {
    match read(text, now()) {
        Ok(understood) => understood.schedule.to_string(),
        Err(wrong) => format!("? {wrong}"),
    }
}

/// What people write, and how it is understood on 27 December 2026 at 10:20.
const PHRASES: &[(&str, &str)] = &[
    // Every day.
    ("every day at 7:30 pm", "Every day at 19:30"),
    ("Every day at 07:30", "Every day at 07:30"),
    ("daily at 9", "Every day at 09:00"),
    ("each day at 21:15", "Every day at 21:15"),
    ("at 9 every day", "Every day at 09:00"),
    ("every single day at 9am", "Every day at 09:00"),
    ("everyday at 9am", "Every day at 09:00"),
    ("7:30", "Every day at 07:30"),
    ("at noon", "Every day at 12:00"),
    ("every day at midday", "Every day at 12:00"),
    ("every day at midnight", "Every day at 00:00"),
    ("every day at 12am", "Every day at 00:00"),
    ("every day at 12 pm", "Every day at 12:00"),
    ("every day at 24:00", "Every day at 00:00"),
    ("every day at 9 and 21", "Every day at 09:00 and 21:00"),
    ("every day at 8, 12 and 18:30", "Every day at 08:00, 12:00 and 18:30"),
    ("every day at 7 and 9 pm", "Every day at 19:00 and 21:00"),
    ("every day at 9 and 5pm", "Every day at 09:00 and 17:00"),
    ("every day at 7 and 9 am", "Every day at 07:00 and 09:00"),
    ("every day at 9 a.m. and at 5 p.m.", "Every day at 09:00 and 17:00"),
    ("every day at 0730", "Every day at 07:30"),
    ("every day at 1930", "Every day at 19:30"),
    ("every day at 7.45pm", "Every day at 19:45"),
    ("every day at 18h30", "Every day at 18:30"),
    ("every day at 18 h", "Every day at 18:00"),
    ("every day at half past seven in the evening", "Every day at 19:30"),
    ("every day at quarter to eight pm", "Every day at 19:45"),
    ("every day at a quarter past 6 pm", "Every day at 18:15"),
    ("every day at ten to six in the morning", "Every day at 05:50"),
    ("every day at twenty-five past 4pm", "Every day at 16:25"),
    ("every day at half seven in the evening", "Every day at 19:30"),
    ("every day at seven thirty pm", "Every day at 19:30"),
    ("every day at seven twenty five am", "Every day at 07:25"),
    ("every day at eight o'clock in the evening", "Every day at 20:00"),
    ("every day at 10 to 5 pm", "Every day at 16:50"),
    ("every morning at 7", "Every day at 07:00"),
    ("every evening at 8", "Every day at 20:00"),
    ("every evening", "Every day at 19:00"),
    ("every night at 11", "Every day at 23:00"),
    ("every night at 2", "Every day at 02:00"),
    ("every afternoon at 3:30", "Every day at 15:30"),
    ("mornings at 6:45", "Every day at 06:45"),
    ("in the evening at 7", "Every day at 19:00"),
    ("every day", "Every day at 09:00"),
    (
        "every day except Sunday at 9",
        "Every Monday, Tuesday, Wednesday, Thursday, Friday and Saturday at 09:00",
    ),
    (
        "every day at 9 but not on Sundays",
        "Every Monday, Tuesday, Wednesday, Thursday, Friday and Saturday at 09:00",
    ),
    ("every day at 9 except weekends", "Every weekday at 09:00"),
    ("twice a day at 9 and 21", "Every day at 09:00 and 21:00"),
    ("twice a day", "Every day at 09:00 and 21:00"),
    ("three times a day", "Every day at 09:00, 15:00 and 21:00"),
    ("3 times daily between 9 and 18", "Every day at 09:00, 13:30 and 18:00"),
    ("once a day at 8:15", "Every day at 08:15"),
    // Days of the week.
    ("weekdays at 8", "Every weekday at 08:00"),
    ("every weekday at 7:30", "Every weekday at 07:30"),
    ("on weekdays at 6 pm", "Every weekday at 18:00"),
    ("Monday to Friday at 8am", "Every weekday at 08:00"),
    ("Mon-Fri 17:45", "Every weekday at 17:45"),
    ("Mon–Fri at 9", "Every weekday at 09:00"),
    ("from Monday through Friday at 8am", "Every weekday at 08:00"),
    ("every working day at 9am", "Every weekday at 09:00"),
    ("weekends at 10", "Every Saturday and Sunday at 10:00"),
    ("every weekend at 10am", "Every Saturday and Sunday at 10:00"),
    ("Mon, Wed and Fri at 6:15", "Every Monday, Wednesday and Friday at 06:15"),
    ("mon wed fri at 6:15pm", "Every Monday, Wednesday and Friday at 18:15"),
    ("Tuesdays and Thursdays at 19:00", "Every Tuesday and Thursday at 19:00"),
    ("Tuesdays & Thursdays, 19:00", "Every Tuesday and Thursday at 19:00"),
    ("every Friday at 5pm", "Every Friday at 17:00"),
    ("every Friday and every Sunday at 5pm", "Every Friday and Sunday at 17:00"),
    ("Friday at 17:00", "Every Friday at 17:00"),
    ("Friday to Monday at 9", "Every Monday, Friday, Saturday and Sunday at 09:00"),
    ("every weekday except Wednesday at 9", "Every Monday, Tuesday, Thursday and Friday at 09:00"),
    ("every Friday night at 11", "Every Friday at 23:00"),
    ("every Friday night at 1", "Every Saturday at 01:00"),
    ("Monday mornings at 8", "Every Monday at 08:00"),
    ("twice a week on Monday and Thursday at 9", "Every Monday and Thursday at 09:00"),
    ("once a week on Tuesday at 9am", "Every Tuesday at 09:00"),
    ("weekly on Tuesday at 9am", "Every Tuesday at 09:00"),
    ("weekly at 9am", "Every Monday at 09:00"),
    ("every week on Friday at noon", "Every Friday at 12:00"),
    ("on the first day of the week at 9am", "Every Monday at 09:00"),
    ("every Tuesday in July at 9am", "Every Tuesday in July at 09:00"),
    // Every so many days or weeks.
    ("every other Tuesday at noon", "Every other Tuesday at 12:00, from 29 December 2026"),
    ("every second Tuesday at noon", "Every other Tuesday at 12:00, from 29 December 2026"),
    ("every other day at 9am", "Every other day at 09:00, from 28 December 2026"),
    ("every second day at 22:00", "Every other day at 22:00, from 27 December 2026"),
    ("every 3 days at 22:00", "Every 3 days at 22:00, from 27 December 2026"),
    ("every three days at 22:00", "Every 3 days at 22:00, from 27 December 2026"),
    ("every two weeks on Friday at 17:00", "Every other Friday at 17:00, from 1 January 2027"),
    ("fortnightly on Friday at 17:00", "Every other Friday at 17:00, from 1 January 2027"),
    (
        "every 3 weeks on Monday and Friday at 9am",
        "Every 3 weeks on Monday and Friday at 09:00, from 28 December 2026",
    ),
    ("every other weekend at 10am", "Every 2 weeks on Saturday and Sunday at 10:00, from 2 January 2027"),
    (
        "every other Tuesday at noon starting 12 January 2027",
        "Every other Tuesday at 12:00, from 12 January 2027",
    ),
    ("every third Friday at 9am", "Every 3 weeks on Friday at 09:00, from 1 January 2027"),
    // Days of the month.
    ("on the 1st and 15th at 9", "On the 1st and 15th of every month at 09:00"),
    ("on the first of the month at 9am", "On the 1st of every month at 09:00"),
    ("on the 1st of every month at 9am", "On the 1st of every month at 09:00"),
    ("every month on the 15th at 9am", "On the 15th of every month at 09:00"),
    ("monthly on the 15th at 9am", "On the 15th of every month at 09:00"),
    ("monthly at 9am", "On the 1st of every month at 09:00"),
    ("last Friday of the month", "On the last Friday of every month at 09:00"),
    ("the last Friday of every month at 5pm", "On the last Friday of every month at 17:00"),
    ("last day of the month at 23:00", "On the last day of every month at 23:00"),
    ("on the last working day of the month at 4pm", "On the last weekday of every month at 16:00"),
    ("first Monday of every quarter", "On the first Monday of January, April, July and October at 09:00"),
    ("last day of the quarter at 9am", "On the last day of March, June, September and December at 09:00"),
    (
        "first and third Monday of the month at 9am",
        "On the first Monday and third Monday of every month at 09:00",
    ),
    (
        "the 1st, 15th and last day of the month at 9am",
        "On the 1st, 15th and last day of every month at 09:00",
    ),
    (
        "on the 1st and on the first Monday of the month at 9am",
        "On the first Monday and 1st of every month at 09:00",
    ),
    ("every second Tuesday of the month at 9am", "On the second Tuesday of every month at 09:00"),
    ("every 31st at 9am", "On the 31st of every month at 09:00"),
    ("every 3 months on the 15th at 9am", "On the 15th of January, April, July and October at 09:00"),
    ("on the 1st of January and July at 9am", "On the 1st of January and July at 09:00"),
    ("the first Monday of September at 9am", "Every year on the first Monday of September at 09:00"),
    ("quarterly on the 5th at 9am", "On the 5th of January, April, July and October at 09:00"),
    // Every year.
    ("every 25 December at 8am", "Every year on the 25th of December at 08:00"),
    ("every year on 3 March at 9am", "Every year on the 3rd of March at 09:00"),
    ("every year on 1 and 2 January at 9am", "Every year on the 1st and 2nd of January at 09:00"),
    ("yearly on March 3rd at 9am", "Every year on the 3rd of March at 09:00"),
    ("every 29 February at 9am", "Every year on the 29th of February at 09:00"),
    // Again and again.
    ("every 3 hours between 9 and 18", "Every 3 hours from 09:00 to 18:00"),
    (
        "every 45 minutes from 8am to 10pm on weekends",
        "Every 45 minutes from 08:00 to 22:00 on Saturdays and Sundays",
    ),
    ("every hour", "Every hour"),
    ("hourly", "Every hour"),
    ("every hour on the hour", "Every hour"),
    ("every half hour", "Every 30 minutes"),
    ("every half an hour from 9 to 17", "Every 30 minutes from 09:00 to 17:00"),
    ("every quarter of an hour", "Every 15 minutes"),
    ("every 90 minutes", "Every 90 minutes"),
    ("every hour and a half", "Every 90 minutes"),
    ("every other hour", "Every 2 hours"),
    ("every hour from 9 to 5", "Every hour from 09:00 to 17:00"),
    ("every hour from 9 to 9", "Every hour from 09:00 to 21:00"),
    ("every hour from 5 to 9", "Every hour from 05:00 to 09:00"),
    ("every hour from 6 to 8 pm", "Every hour from 18:00 to 20:00"),
    ("every hour 9-17 on weekdays", "Every hour from 09:00 to 17:00 on weekdays"),
    ("every hour from 10pm to 2am", "Every hour from 22:00 to 02:00"),
    ("every 2 hours starting at 9am", "Every 2 hours from 09:00 to 23:59"),
    ("weekdays every 20 minutes between 8:00 and 9:00", "Every 20 minutes from 08:00 to 09:00 on weekdays"),
    ("every 20 minutes every other day", "Every 20 minutes, every other day, from 27 December 2026"),
    ("4 times an hour from 9 to 10", "Every 15 minutes from 09:00 to 10:00"),
    // Once.
    ("tomorrow at 6", "On 28 December 2026 at 06:00"),
    ("tomorrow evening", "On 28 December 2026 at 19:00"),
    ("today at 6", "On 27 December 2026 at 18:00"),
    ("tonight at 8", "On 27 December 2026 at 20:00"),
    ("this evening at 8", "On 27 December 2026 at 20:00"),
    ("on 3 March 2027 at 10", "On 3 March 2027 at 10:00"),
    ("on March 3, 2027 at 10am", "On 3 March 2027 at 10:00"),
    ("3rd of March 2027, 10:00", "On 3 March 2027 at 10:00"),
    ("on 3 March at 10am", "On 3 March 2027 at 10:00"),
    ("2027-03-03 10:00", "On 3 March 2027 at 10:00"),
    ("3.3.2027 at 10:00", "On 3 March 2027 at 10:00"),
    ("25/12/2027 at 10:00", "On 25 December 2027 at 10:00"),
    ("12/25/2027 at 10:00", "On 25 December 2027 at 10:00"),
    ("3/4/2027 at 10:00", "On 3 April 2027 at 10:00"),
    ("on 1, 5 and 9 March at 10am", "On 1 March 2027, 5 March 2027 and 9 March 2027 at 10:00"),
    ("next Friday at 9am", "On 1 January 2027 at 09:00"),
    ("this Friday at 9am", "On 1 January 2027 at 09:00"),
    ("in 20 minutes", "On 27 December 2026 at 10:40"),
    ("in half an hour", "On 27 December 2026 at 10:50"),
    ("in 3 days at 8am", "On 30 December 2026 at 08:00"),
    ("two hours from now", "On 27 December 2026 at 12:20"),
    // From when until when.
    ("every day at 9 until 1 April", "Every day at 09:00, until 1 April 2027"),
    ("every day at 9 till the end of March", "Every day at 09:00, until 31 March 2027"),
    ("every day at 9 until April", "Every day at 09:00, until 31 March 2027"),
    ("for the next 5 days at 20:00", "Every day at 20:00, from 27 December 2026 until 31 December 2026"),
    ("for the next 5 days at 9:30", "Every day at 09:30, from 28 December 2026 until 1 January 2027"),
    ("the next 3 days at 20:00", "Every day at 20:00, from 27 December 2026 until 29 December 2026"),
    ("every Monday at 9am for 4 weeks", "Every Monday at 09:00, from 28 December 2026 until 24 January 2027"),
    ("from 1 to 5 March at 9am", "Every day at 09:00, from 1 March 2027 until 5 March 2027"),
    ("every day from 1 March to 1 April at 9am", "Every day at 09:00, from 1 March 2027 until 1 April 2027"),
    (
        "every day from 20 December to 5 January at 9am",
        "Every day at 09:00, from 20 December 2027 until 5 January 2028",
    ),
    ("every day at 9am starting tomorrow", "Every day at 09:00, from 28 December 2026"),
    ("every day next week at 9am", "Every day at 09:00, from 28 December 2026 until 3 January 2027"),
    ("every day in March 2027 at 9am", "Every day at 09:00, from 1 March 2027 until 31 March 2027"),
    ("weekdays from June to August at 9am", "Every weekday in June, July and August at 09:00"),
    // Several at once.
    ("weekdays at 7:30 and weekends at 9", "Every weekday at 07:30; every Saturday and Sunday at 09:00"),
    ("weekdays at 7:30, weekends at 9", "Every weekday at 07:30; every Saturday and Sunday at 09:00"),
    (
        "Mondays at 7 pm, Tuesdays at 8 pm and Sundays at 9 pm",
        "Every Monday at 19:00; every Tuesday at 20:00; every Sunday at 21:00",
    ),
    (
        "weekdays at 7:30 and weekends at 9 until 1 April",
        "Every weekday at 07:30, until 1 April 2027; every Saturday and Sunday at 09:00, until 1 April 2027",
    ),
    // Slips of the pen.
    ("evry day at 9am", "Every day at 09:00"),
    ("every tuseday at 9am", "Every Tuesday at 09:00"),
    ("every wensday at 9am", "Every Wednesday at 09:00"),
    ("weekdys at 9am", "Every weekday at 09:00"),
    ("on 3 Febuary 2027 at 9am", "On 3 February 2027 at 09:00"),
    ("tommorow at 9am", "On 28 December 2026 at 09:00"),
    ("tomorow at 9am", "On 28 December 2026 at 09:00"),
];

#[test]
fn people_are_understood() {
    let wrong: Vec<String> = PHRASES
        .iter()
        .filter_map(|(text, expected)| {
            let said = said(text);
            (said != *expected).then(|| format!("{text}\n    is      {said}\n    and not {expected}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{} of {}:\n{}", wrong.len(), PHRASES.len(), wrong.join("\n"));
}

#[test]
fn our_own_sentences_mean_the_same_whenever_they_are_read() {
    let later = date(2031, 6, 3).at(23, 59, 0, 0);
    for (text, _) in PHRASES {
        let schedule = read(text, now()).unwrap().schedule;
        let sentence = schedule.to_string();
        let again = read(&sentence, later).unwrap_or_else(|wrong| panic!("{sentence}: {wrong}"));
        assert_eq!(again.schedule, schedule, "{sentence}");
        assert_eq!(from_model(&sentence, now()), Ok(schedule), "{sentence}");
    }
}

#[test]
fn what_makes_no_sense_is_refused_and_never_guessed() {
    for (text, words) in [
        ("", "Nothing was said"),
        ("   ", "Nothing was said"),
        ("at sunrise", "sun"),
        ("every day at dusk", "sun"),
        ("when I get home", "clock"),
        ("if it rains at 9", "clock"),
        ("on bank holidays at 9", "not clear"),
        ("on holidays", "holidays"),
        ("sometimes", "open"),
        ("every day at 9 utc", "this computer"),
        ("30 7 * * 1", "cron"),
        ("* * * * *", "cron"),
        ("never", "Without a schedule"),
        ("every 30 seconds", "once a minute"),
        ("every 36 hours", "a day or more"),
        ("every monday or tuesday at 9", "or"),
        ("on 31 April 2027 at 9", "There is no 31st of April"),
        ("on 29 February 2027 at 9", "There is no 29th of February 2027"),
        ("on the 32nd at 9", "not clear"),
        ("on the 31st of June and September at 9", "None of these months has a 31st"),
        ("every 5 months on the 1st", "come out even"),
        ("every 2 years on 3 March", "rhythm"),
        ("every day at 25:00", "not clear"),
        ("every day at 9:75", "not clear"),
        ("every day at", "missing"),
        ("every day at 9 and", "missing"),
        ("every", "missing"),
        ("every hour from 21:00 to 21:00", "same time"),
        ("every hour until 18:00", "when it begins"),
        ("every morning at 19:00", "another time"),
        ("twice a day at 9", "2 times a day"),
        ("twice a week", "which days"),
        ("three times a week on Monday and Friday", "3 times a week"),
        ("every Friday the 13th at 9", "cannot both"),
        ("every other weekday", "several things"),
        ("on the second last Friday of the month", "not clear"),
        ("Monday at 9 and Tuesday", "which time belongs"),
        ("every day at 9, 5 times", "cannot count"),
        ("every day except every day", "Only days"),
        ("weekdays except weekdays", "no day"),
        ("on 3 March 2027 at 9 until April", "single date"),
        ("every day at 9 from 5 March 2027 until 1 March 2027", "before it begins"),
        ("now", "later"),
        ("open the bank", "not clear"),
    ] {
        match read(text, now()) {
            Ok(understood) => panic!("“{text}” was read as {}", understood.schedule),
            Err(wrong) => {
                assert!(wrong.what.contains(words), "“{text}”: {wrong}");
                assert_ne!(wrong.hint, "");
            }
        }
    }
    assert!(read(&"every day ".repeat(100), now()).is_err());
}

#[test]
fn our_sentences_mean_the_same_on_the_very_day() {
    // At 10:20, "today at 6" is in the evening, but a date with 06:00 is what it says.
    for sentence in
        ["On 27 December 2026 at 06:00", "On 27 December 2026 at 10:00", "Every hour from 11:00 to 10:00"]
    {
        assert_eq!(read(sentence, now()).unwrap().schedule.to_string(), sentence);
    }
    assert!(read("0\u{20b5}", now()).is_err(), "and nothing that is typed breaks it");
}

#[test]
fn what_was_assumed_is_said() {
    for (text, words) in [
        ("every evening", "No time was given, so it is 19:00."),
        ("weekdays at 8", "For the evening, say 20:00."),
        ("every day at 3:30", "For the afternoon, say 15:30."),
        ("Friday at 17:00", "For just one time, say “this Friday”."),
        ("3/4/2027 at 9:30", "not 4 March 2027"),
        ("every third Friday at 9:30", "on the 3rd Friday of the month"),
        ("on 3 March at 9:30", "For each year"),
        ("next Friday at 9:30", "not 8 January 2027"),
        ("on the 31st at 9:30", "too short"),
        ("every tuseday at 9:30", "“tuseday” was read as “Tuesday”."),
        ("every 7 hours", "anew at midnight"),
        ("every hour from 6 to 8 pm", "It begins at 18:00."),
        ("every day at 7 and 9 pm", "19:00"),
        ("on Friday at midnight", "Midnight is where the day begins"),
        ("every Friday night at 1", "after midnight"),
        ("weekly at 9:30", "it is Monday"),
        ("every day at 9:30 until April", "The last day is 31 March 2027."),
        ("on 3 March 2020 at 9:30", "over already"),
    ] {
        let notes = read(text, now()).unwrap().notes;
        assert!(notes.iter().any(|note| note.contains(words)), "“{text}”: {notes:?}");
    }
    for clear in
        ["every weekday at 7:30", "every day at 7:30 pm", "on the 1st and 15th at 21:00", "every 3 hours"]
    {
        assert_eq!(read(clear, now()).unwrap().notes, Vec::<String>::new(), "{clear}");
    }
}

#[test]
fn a_model_has_to_answer_in_our_words() {
    let schedule = from_model(" every weekday at 07:30. ", now()).unwrap();
    assert_eq!(schedule.to_string(), "Every weekday at 07:30");
    for answer in ["weekdays at 7:30", "Sure! Every weekday at 07:30", "Every weekday", "", "I do not know"] {
        assert!(from_model(answer, now()).is_err(), "{answer}");
    }
    // The examples that it is given are such sentences.
    for example in SENTENCES.lines().skip(2) {
        let sentence = example.rsplit(": ").next().unwrap();
        from_model(sentence, now()).unwrap_or_else(|wrong| panic!("{sentence}: {wrong}"));
    }
}

#[test]
fn what_the_docs_say_is_true() {
    let page = include_str!("../../../../../docs/schedules.md");
    let rows =
        page.lines().filter_map(|line| line.strip_prefix("| `")?.strip_suffix(" |")?.split_once("` | "));
    let mut examples = 0;
    for (text, meaning) in rows {
        assert_eq!(said(text), meaning, "for {text}");
        examples += 1;
    }
    assert!(examples > 15, "where are the examples?");
}
