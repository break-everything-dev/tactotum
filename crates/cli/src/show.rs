//! How things look in a terminal.

use std::fmt::Write as _;
use std::io::{self, IsTerminal as _, Write as _};

use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp, ToSpan as _};
use serde::Serialize;
use tactotum_core::run::{Outcome, Run, Source, Step};
use tactotum_core::text::plain;
use tactotum_protocol::{Due, Health, Reading, RunCard, TaskCard};

/// Prints a line. If nobody reads it any more, as in `tactotum log | head`, that is no trouble.
pub fn line(text: impl AsRef<str>) {
    if writeln!(io::stdout(), "{}", text.as_ref()).is_err() {
        std::process::exit(0);
    }
}

/// Prints something on the side, for people and not for the next program.
pub fn aside(text: impl AsRef<str>) {
    // There is nobody left to tell if this fails.
    let _ = writeln!(io::stderr(), "{}", text.as_ref());
}

/// Prints a value for other programs.
pub fn json(value: &impl Serialize) {
    if let Ok(text) = serde_json::to_string_pretty(value) {
        line(text);
    }
}

/// Prints something that happens, for other programs: one line each.
pub fn json_line(value: &impl Serialize) {
    if let Ok(text) = serde_json::to_string(value) {
        line(text);
    }
}

/// Somebody sits in front of it and can answer.
pub fn somebody_is_there() -> bool {
    io::stdin().is_terminal() && io::stderr().is_terminal()
}

/// Somebody sees what is printed. It does not go into a file or to another program.
pub fn somebody_reads() -> bool {
    io::stdout().is_terminal()
}

/// Prints rows with columns of the same width.
pub fn table(rows: &[Vec<String>]) {
    let count = rows.iter().map(Vec::len).max().unwrap_or_default();
    let width =
        |column: usize| rows.iter().filter_map(|row| row.get(column)).map(|cell| cell.chars().count()).max();
    let widths: Vec<usize> = (0..count).map(|column| width(column).unwrap_or_default()).collect();
    for row in rows {
        let mut text = String::new();
        for (cell, width) in row.iter().zip(&widths) {
            // Writing to a string cannot fail.
            let _ = write!(text, "{cell:<width$}  ");
        }
        line(text.trim_end());
    }
}

/// `today at 19:30`, `Friday at 7:30`, `3 March 2027 at 10:00`
pub fn when(at: Timestamp) -> String {
    let zone = TimeZone::system();
    when_seen_from(at, zone.to_datetime(Timestamp::now()).date(), &zone)
}

/// `today`, `Friday`, `3 March 2027`
pub fn day(day: Date) -> String {
    day_seen_from(day, TimeZone::system().to_datetime(Timestamp::now()).date())
}

fn when_seen_from(at: Timestamp, today: Date, zone: &TimeZone) -> String {
    let at = zone.to_datetime(at);
    format!("{} at {}", day_seen_from(at.date(), today), at.strftime("%H:%M"))
}

fn day_seen_from(day: Date, today: Date) -> String {
    match day.duration_since(today).as_hours() / 24 {
        -1 => "yesterday".to_owned(),
        0 => "today".to_owned(),
        1 => "tomorrow".to_owned(),
        2..=6 => day.strftime("%A").to_string(),
        _ if day.year() == today.year() || day < today.saturating_add(3.months()) && day > today => {
            day.strftime("%-d %B").to_string()
        }
        _ => day.strftime("%-d %B %Y").to_string(),
    }
}

/// `12 s`, `3 min`, `1 h 5 min`
pub fn how_long(time: SignedDuration) -> String {
    let seconds = time.as_secs();
    match seconds {
        ..60 => format!("{seconds} s"),
        60..3600 if seconds % 60 == 0 || seconds > 600 => format!("{} min", seconds / 60),
        60..3600 => format!("{} min {} s", seconds / 60, seconds % 60),
        _ => format!("{} h {} min", seconds / 3600, seconds / 60 % 60),
    }
}

/// `340 KB`, `1.2 GB`
pub fn how_large(bytes: u64) -> String {
    let (size, unit) = match bytes {
        ..1_000 => return format!("{bytes} bytes"),
        1_000..1_000_000 => (bytes as f64 / 1e3, "KB"),
        1_000_000..1_000_000_000 => (bytes as f64 / 1e6, "MB"),
        _ => (bytes as f64 / 1e9, "GB"),
    };
    if size < 10.0 { format!("{size:.1} {unit}") } else { format!("{size:.0} {unit}") }
}

/// How a run has ended: the word for it, and why.
pub fn outcome(outcome: Option<&Outcome>) -> (&'static str, String) {
    let (word, why) = match outcome {
        None => ("running", ""),
        Some(Outcome::Done(why)) => ("done", why.as_str()),
        Some(Outcome::Failed(why)) => ("failed", why.as_str()),
        Some(Outcome::Money(why)) => ("money", why.as_str()),
        Some(Outcome::NeedsYou(why)) => ("needs you", why.as_str()),
        Some(Outcome::Declined(why)) => ("not wanted", why.as_str()),
        Some(Outcome::Stopped(why)) => ("stopped", why.as_str()),
        Some(Outcome::Skipped(why)) => ("left out", why.as_str()),
    };
    (word, plain(why, 400))
}

/// One line about a run.
pub fn run_row(run: &Run) -> Vec<String> {
    let (word, why) = outcome(run.outcome.as_ref());
    let took = run.ended.map(|ended| how_long(ended.duration_since(run.started))).unwrap_or_default();
    vec![run.id.0.clone(), when(run.started), plain(&run.title, 50), word.to_owned(), took, plain(&why, 70)]
}

/// What went wrong and has not been seen yet. Returns whether there was anything.
pub fn attention(runs: &[Run]) -> bool {
    if runs.is_empty() {
        return false;
    }
    line("This went wrong, or needs you:");
    let row = |run: &Run| {
        let (word, why) = outcome(run.outcome.as_ref());
        vec!["!!".to_owned(), when(run.started), plain(&run.title, 50), word.to_owned(), plain(&why, 90)]
    };
    table(&runs.iter().map(row).collect::<Vec<_>>());
    line("“tactotum log” and the name of the task say more. “tactotum seen” puts this away.");
    true
}

/// Whether anything starts by itself. Returns whether it is paused.
pub fn paused(paused: bool, until: Option<Timestamp>) -> bool {
    if paused {
        let until = until.map(|until| format!(" until {}", when(until))).unwrap_or_default();
        line(format!("Everything is paused{until}: nothing starts by itself. “tactotum resume” ends this."));
    }
    paused
}

/// `3. Tapped “Play” (known, 0.4 s)`
pub fn step(step: &Step) -> String {
    let source = match step.source {
        Source::Route => "known",
        Source::Model => "decided",
        Source::Hand => "by hand",
    };
    let seconds = (step.decided_millis + step.acted_millis) as f64 / 1000.0;
    format!("{:>3}. {} ({source}, {seconds:.1} s)", step.number, plain(&step.what, 200))
}

/// Everything about a run.
pub fn run(card: &RunCard) {
    let run = &card.run;
    let (word, why) = outcome(run.outcome.as_ref());
    line(format!("{}: {word}. {why}", plain(&run.title, 100)));
    let mut rows = vec![vec!["Began".to_owned(), when(run.started)]];
    if let Some(ended) = run.ended {
        rows.push(vec!["Took".to_owned(), how_long(ended.duration_since(run.started))]);
    }
    if !run.phone.0.is_empty() {
        rows.push(vec!["Phone".to_owned(), plain(&run.phone.0, 60)]);
    }
    if !run.models.is_empty() {
        let tokens = run.effort.tokens_read + run.effort.tokens_written;
        let effort =
            format!("{}: {} questions, {tokens} tokens", run.models.join(", "), run.effort.questions);
        rows.push(vec!["Asked".to_owned(), plain(&effort, 200)]);
    }
    if let Some(film) = &card.film {
        rows.push(vec!["Film".to_owned(), film.clone()]);
    }
    let kept = if card.kept {
        Some("for good".to_owned())
    } else {
        card.until.map(|until| format!("until {}", when(until)))
    };
    rows.extend(kept.map(|kept| vec!["Kept".to_owned(), kept]));
    table(&rows);
    if !card.steps.is_empty() {
        line("");
        for one in &card.steps {
            line(step(one));
            if let Some(why) = &one.why {
                line(format!("     {}", plain(why, 200)));
            }
        }
    }
}

/// What a schedule was understood as.
pub fn reading(reading: &Reading) {
    if let Some(problem) = &reading.problem {
        return line(problem);
    }
    if reading.plain.is_empty() {
        return line("No schedule: it runs when you start it.");
    }
    line(format!("{}.", reading.plain));
    for note in &reading.notes {
        line(format!("  {note}"));
    }
    if let Some(next) = reading.next.first() {
        let more: Vec<String> = reading.next.iter().skip(1).take(2).map(|&at| when(at)).collect();
        let then = if more.is_empty() { String::new() } else { format!(", then {}", more.join(", ")) };
        line(format!("Next: {}{then}.", when(*next)));
    } else {
        line("There is no next time.");
    }
}

/// Everything about a task.
pub fn task(card: &TaskCard) {
    let task = &card.task;
    line(format!("{} ({})", plain(&task.title, 100), task.id.0));
    if let Some(problem) = &card.problem {
        line(format!("There is a mistake in its file: {problem}"));
    }
    reading(&card.reading);
    if !task.enabled {
        line("It is switched off.");
    }
    line("");
    line(&task.instructions);
    line("");
    let mut rows = Vec::new();
    let mut row = |name: &str, value: String| rows.push(vec![name.to_owned(), value]);
    if let Some(phone) = &task.phone {
        row("Phone", plain(&phone.0, 60));
    }
    row(
        "Memory",
        match &task.memory {
            tactotum_core::task::Memory::Off => "none".to_owned(),
            tactotum_core::task::Memory::Own => "a notebook of its own".to_owned(),
            tactotum_core::task::Memory::Shared(name) => format!("the notebook “{name}”"),
        },
    );
    let may: Vec<&str> = [(task.allowed.send, "send"), (task.allowed.delete, "delete")]
        .iter()
        .filter(|(may, _)| *may)
        .map(|(_, what)| *what)
        .collect();
    row(
        "May",
        if may.is_empty() { "asks before it sends or deletes something".to_owned() } else { may.join(", ") },
    );
    if !task.allowed.apps.is_empty() {
        row("Apps", task.allowed.apps.join(", "));
    }
    row("At most", format!("{} minutes", task.minutes));
    if let Some(usual) = card.usual_seconds {
        row("Usually", how_long(SignedDuration::from_secs(i64::from(usual))));
    }
    if let Some(last) = &card.last {
        let (word, why) = outcome(last.outcome.as_ref());
        row("Last", format!("{}: {word}. {why}", when(last.started)));
    }
    table(&rows);
    if !card.route.is_empty() {
        line("");
        line("How it is done:");
        for (number, step) in (1..).zip(&card.route) {
            line(format!("{number:>3}. {step}"));
        }
    }
}

/// One line about something that is due.
pub fn due_row(due: &Due) -> Vec<String> {
    let remark = match (due.skipped, due.moved_from) {
        (true, _) => "left out".to_owned(),
        (_, Some(from)) => format!("put off from {}", when(from)),
        _ => String::new(),
    };
    vec![when(due.at), plain(&due.title, 50), remark]
}

/// A sign for how something is.
pub const fn health(health: Health) -> &'static str {
    match health {
        Health::Good => "ok",
        Health::Fair => "--",
        Health::Bad => "!!",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_said_as_people_say_them() {
        let zone = TimeZone::get("Europe/Paris").unwrap();
        let today = Date::constant(2026, 12, 27);
        for (at, expected) in [
            ("2026-12-27T18:30:00Z", "today at 19:30"),
            ("2026-12-27T23:30:00Z", "tomorrow at 00:30"),
            ("2026-12-26T18:30:00Z", "yesterday at 19:30"),
            ("2026-12-29T06:30:00Z", "Tuesday at 07:30"),
            ("2026-12-03T06:30:00Z", "3 December at 07:30"),
            ("2027-01-15T06:30:00Z", "15 January at 07:30"),
            ("2028-01-15T06:30:00Z", "15 January 2028 at 07:30"),
        ] {
            assert_eq!(when_seen_from(at.parse().unwrap(), today, &zone), expected);
        }
    }

    #[test]
    fn sizes_and_lengths_are_short() {
        assert_eq!(
            (how_large(999), how_large(1_250_000), how_large(42_000)),
            ("999 bytes".into(), "1.2 MB".into(), "42 KB".into())
        );
        let long = |seconds| how_long(SignedDuration::from_secs(seconds));
        assert_eq!(
            (long(9), long(75), long(180), long(3900)),
            ("9 s".into(), "1 min 15 s".into(), "3 min".into(), "1 h 5 min".into())
        );
    }
}
