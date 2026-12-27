//! The day as it unfolds: what was done, what is being done, what comes.

use jiff::Timestamp;
use serde::Serialize;
use tactotum_core::run::{Outcome, Run};
use tactotum_core::task::TaskId;
use tactotum_protocol::{Due, Wish};

use super::known::{Known, Live};
use super::time::{Now, lasts, number};

mod before;

/// What has gone well and is longer ago than so many runs is folded into one row.
const FRESH: usize = 3;
/// The same while something is running, which has to be in sight.
const FRESH_WHILE_BUSY: usize = 1;
/// So many steps of what is running are in sight.
const STEPS: usize = 5;
/// So much of tomorrow is worth seeing today.
const TOMORROW: usize = 5;

/// What the page shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct View {
    /// `Sunday, 27 December`
    pub date: String,
    /// The day in one sentence.
    pub headline: String,
    /// Whether the service has told us everything.
    pub loaded: bool,
    /// There is not a single task yet.
    pub empty: bool,
    /// Nothing starts by itself, in a sentence.
    pub paused: String,
    /// What waits for an answer.
    pub questions: Vec<Asked>,
    /// The time that stands in what somebody is writing.
    pub wish: String,
    /// What went wrong, today or before, until somebody has looked at it.
    pub missed: Vec<Row>,
    /// The same in a sentence.
    pub missed_title: String,
    /// How many of them are not in sight.
    pub missed_more: String,
    /// The day, from the morning on.
    pub rows: Vec<Row>,
}

/// Something that a task may not do alone.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Asked {
    pub key: String,
    pub run: String,
    pub asks: String,
    pub what: String,
    pub until: String,
}

/// One place on the line of the day. Not every kind uses every field.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Row {
    pub key: String,
    /// `ran`, `earlier`, `past`, `live`, `now`, `due`, `more` or `day`.
    pub kind: &'static str,
    pub time: String,
    pub title: String,
    /// Room before it: the longer nothing happens, the more.
    pub gap: u32,
    /// The line above and below the touch: `done`, `ahead` or `none`.
    pub above: &'static str,
    pub below: &'static str,
    pub touched: &'static str,
    /// How it went or how it stands, in a few words.
    pub how: String,
    /// What Tactotum itself says about it.
    pub report: String,
    /// It went wrong, or needs somebody.
    pub trouble: bool,
    pub run: String,
    pub task: String,
    pub phone: String,
    pub steps: Vec<StepRow>,
    /// It is the next thing that happens.
    pub next: bool,
    /// It will be left out.
    pub off: bool,
    /// It was put off.
    pub moved: bool,
    /// The buttons, where their words depend on something.
    pub undo: String,
    pub later: String,
    pub open: bool,
    /// Exactly when it is due, for whoever wants to leave out this one.
    pub at: String,
    /// `Only tomorrow at 19:30`
    pub once: String,
    /// It is due again today.
    pub again_today: bool,
    /// From where several times are counted.
    pub from: String,
    /// So many days ago, of a day that is over.
    pub back: u32,
}

/// What somebody has unfolded.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Unfolded {
    /// What has gone well earlier today.
    pub today: bool,
    /// All that went wrong.
    pub missed: bool,
    /// So many of the days before.
    pub days: u32,
}

/// One step of what is running.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StepRow {
    pub key: String,
    pub what: String,
    /// It is being done at this moment.
    pub busy: bool,
    /// Something comes before it, and after it.
    pub above: bool,
    pub below: bool,
}

/// The page.
pub fn view(known: &Known, unfolded: Unfolded, wish: Option<&Wish>) -> View {
    let now = &known.now;
    let today = now.today();
    let past: Vec<&Run> = {
        let mut runs: Vec<_> =
            known.runs.iter().flatten().filter(|run| now.day_of(run.started) == today).collect();
        runs.sort_by_key(|run| run.started);
        runs
    };
    let upcoming = known.upcoming.as_deref().unwrap_or_default();
    let due: Vec<&Due> = upcoming.iter().filter(|due| now.day_of(due.at) <= today).collect();
    let tomorrow: Vec<&Due> =
        upcoming.iter().filter(|due| (now.day_of(due.at) - today).get_days() == 1).collect();
    let loaded = known.tasks.is_some() && known.runs.is_some() && known.upcoming.is_some();
    let mut rows = Vec::new();
    before::push_days(&mut rows, known, unfolded.days);
    let fresh = if known.live.is_empty() { FRESH } else { FRESH_WHILE_BUSY };
    push_past(&mut rows, &past, now, fresh, unfolded.today);
    let ran = rows.len();
    push_present(&mut rows, known);
    push_due(&mut rows, &due, known);
    push_tomorrow(&mut rows, &tomorrow, known, due.iter().all(|due| due.skipped));
    paint(&mut rows, ran);
    View {
        date: with_next(now, upcoming, known.paused),
        headline: if loaded { headline(known, &past, upcoming) } else { "One moment…".into() },
        loaded,
        empty: loaded && known.tasks.iter().flatten().next().is_none(),
        paused: paused(known),
        wish: wish.map(heard).unwrap_or_default(),
        missed: before::missed(known, unfolded.missed),
        missed_title: before::missed_title(known),
        missed_more: before::missed_more(known, unfolded.missed),
        questions: known.questions.iter().map(|question| asked(question, known)).collect(),
        rows,
    }
}

/// What we make of a sentence with a time in it, before anybody presses anything.
fn heard(wish: &Wish) -> String {
    let plain = std::iter::once(format!("{}.", wish.reading.plain)).chain(wish.reading.notes.iter().cloned());
    let plain = plain.collect::<Vec<_>>().join(" ");
    format!("{plain} “Make it a task” takes that as its time. “Do it once” does it right now.")
}

fn asked(question: &tactotum_protocol::Question, known: &Known) -> Asked {
    let title = known.live(&question.run).map_or("A task", |live| live.run.title.as_str());
    Asked {
        key: question.run.0.clone(),
        run: question.run.0.clone(),
        asks: format!("{title} asks:"),
        what: may_i(&question.what),
        until: format!("It waits until {} and then gives up.", known.now.clock(question.until)),
    }
}

/// `Tap “Send” in Messages` as a question.
fn may_i(what: &str) -> String {
    let mut letters = what.chars();
    let first = letters.next().map(|first| first.to_lowercase().to_string()).unwrap_or_default();
    format!("May I {first}{}?", letters.as_str().trim_end_matches(['.', '?']))
}

/// Whether nothing starts by itself, and for how long.
pub fn paused(known: &Known) -> String {
    match (known.paused, known.paused_until) {
        (false, _) => String::new(),
        (true, None) => "Everything is paused. Nothing starts by itself until you say so.".into(),
        (true, Some(until)) => {
            format!(
                "Everything is paused until {}. Nothing starts by itself before.",
                known.now.moment(until)
            )
        }
    }
}

fn headline(known: &Known, past: &[&Run], upcoming: &[Due]) -> String {
    if !known.questions.is_empty() {
        let count = known.questions.len();
        return if count == 1 {
            "One task is waiting for your answer.".into()
        } else {
            format!("{} tasks are waiting for your answer.", number(count))
        };
    }
    if let Some(live) = known.live.first() {
        return format!("Working on “{}”.", live.run.title.trim_end_matches('.'));
    }
    if known.paused {
        return match known.paused_until {
            Some(until) => format!("Paused until {}.", known.now.moment(until)),
            None => "Everything is paused.".into(),
        };
    }
    let count = |wanted: fn(&Outcome) -> bool| {
        past.iter().filter(|run| run.outcome.as_ref().is_some_and(wanted)).count()
    };
    let done = count(|how| matches!(how, Outcome::Done(_)));
    // Whoever says no, or keeps away from money, has done nothing wrong.
    let failed = count(|how| matches!(how, Outcome::Failed(_)));
    let yours = count(|how| matches!(how, Outcome::NeedsYou(_)));
    let trouble = match (failed, yours) {
        (0, 0) => String::new(),
        (0, 1) => "one needs you".into(),
        (0, _) => format!("{} need you", number(yours).to_lowercase()),
        (1, 0) => "one did not work".into(),
        (_, 0) => format!("{} did not work", number(failed).to_lowercase()),
        _ => format!("{} went wrong", number(failed + yours).to_lowercase()),
    };
    match (done, trouble.is_empty()) {
        (0, true) if known.tasks.iter().flatten().next().is_none() => "Nothing to do yet.".into(),
        (0, true) => match upcoming.iter().find(|due| !due.skipped) {
            Some(due) if known.now.day_of(due.at) == known.now.today() => {
                format!("Nothing to do until {}.", known.now.clock(due.at))
            }
            _ => "Nothing to do today.".into(),
        },
        (0, false) => match (failed, yours) {
            (1, 0) => "One thing did not work today.".into(),
            (0, 1) => "One thing needs you.".into(),
            _ => format!("{} things went wrong today.", number(failed + yours)),
        },
        (1, true) => "One thing done today.".into(),
        (_, true) => format!("{} things done today.", number(done)),
        (1, false) => format!("One thing done today, {trouble}."),
        (_, false) => format!("{} things done today, {trouble}.", number(done)),
    }
}

/// The date, and what happens next.
fn with_next(now: &Now, upcoming: &[Due], paused: bool) -> String {
    let next = upcoming.iter().find(|due| !due.skipped);
    match next {
        Some(_) if paused => now.date(),
        Some(due) => format!("{}. Next, {}: {}", now.date(), now.when(due.at), due.title),
        None => now.date(),
    }
}

fn push_past(rows: &mut Vec<Row>, past: &[&Run], now: &Now, fresh: usize, unfolded: bool) {
    let fine = |run: &Run| matches!(run.outcome, Some(Outcome::Done(_) | Outcome::Skipped(_)));
    let old = past.len().saturating_sub(fresh);
    let folded: Vec<_> = past[..old].iter().filter(|run| fine(run)).collect();
    // One row for a single run would save nothing.
    let folds = folded.len() > 1;
    if folds {
        let since = now.clock(folded[0].started);
        rows.push(Row {
            key: "earlier".into(),
            kind: "earlier",
            time: since,
            title: format!("{} more, all as they should be", number(folded.len())),
            touched: "done",
            open: unfolded,
            ..Row::default()
        });
    }
    for (place, run) in past.iter().enumerate() {
        if folds && !unfolded && place < old && fine(run) {
            continue;
        }
        let before = place.checked_sub(1).map(|before| past[before].ended.unwrap_or(past[before].started));
        rows.push(ran(run, now, before));
    }
}

fn ran(run: &Run, now: &Now, before: Option<Timestamp>) -> Row {
    let went = went(run);
    Row {
        key: format!("run {}", run.id.0),
        kind: "ran",
        time: now.clock(run.started),
        title: run.title.clone(),
        gap: room(before, run.started),
        touched: went.touched,
        how: went.how,
        report: went.report,
        trouble: went.trouble,
        run: run.id.0.clone(),
        ..Row::default()
    }
}

/// How a run went, as it is said everywhere in the window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Went {
    /// The sign: `done`, `failed`, `you`, `money` or `out`.
    pub touched: &'static str,
    /// In a few words.
    pub how: String,
    /// In the words of Tactotum.
    pub report: String,
    /// It went wrong, or needs somebody.
    pub trouble: bool,
}

/// Puts the outcome of a run into words.
pub fn went(run: &Run) -> Went {
    let took =
        run.ended.map(|ended| lasts((ended.as_second() - run.started.as_second()).max(0).unsigned_abs()));
    let took = took.unwrap_or_default();
    let (touched, how, report) = match &run.outcome {
        Some(Outcome::Done(report)) if run.task.is_none() => ("done", format!("{took}, just once"), report),
        Some(Outcome::Done(report)) => ("done", took, report),
        Some(Outcome::Failed(why)) => ("failed", "Did not work".into(), why),
        Some(Outcome::Money(why)) => ("money", "Stopped before money".into(), why),
        Some(Outcome::NeedsYou(why)) => ("you", "Needs you".into(), why),
        Some(Outcome::Declined(why)) => ("out", "You said no".into(), why),
        Some(Outcome::Stopped(why)) => ("out", "Stopped".into(), why),
        Some(Outcome::Skipped(why)) => ("out", "Left out".into(), why),
        None => {
            return Went { touched: "now", how: "Going on".into(), report: String::new(), trouble: false };
        }
    };
    Went { touched, how, report: report.clone(), trouble: matches!(touched, "failed" | "you") }
}

fn push_present(rows: &mut Vec<Row>, known: &Known) {
    let now = &known.now;
    if known.live.is_empty() {
        let last = known.runs.iter().flatten().next().and_then(|run| run.ended);
        rows.push(Row {
            key: "now".into(),
            kind: "now",
            time: now.clock(now.at),
            gap: room(last, now.at),
            touched: "now",
            ..Row::default()
        });
    }
    for live in &known.live {
        rows.push(running(live, known));
    }
}

fn running(live: &Live, known: &Known) -> Row {
    let run = &live.run;
    let usual = run.task.as_ref().and_then(|task| known.task(&task.0)).and_then(|card| card.usual_seconds);
    let began = known.now.ago(run.started);
    let how = match usual {
        Some(usual) => format!("Began {began}. Usually takes {}.", lasts(usual.into())),
        None => format!("Began {began}."),
    };
    Row {
        key: format!("run {}", run.id.0),
        kind: "live",
        time: known.now.clock(run.started),
        title: run.title.clone(),
        gap: 8,
        touched: "now",
        how,
        run: run.id.0.clone(),
        phone: known.phone_of(run),
        steps: steps(live, known.busy_with(live)),
        ..Row::default()
    }
}

/// The latest steps of what is running, and what it does at this moment.
pub fn steps(live: &Live, busy: String) -> Vec<StepRow> {
    let hidden = live.steps.len().saturating_sub(STEPS);
    let mut rows: Vec<_> = live.steps[hidden..]
        .iter()
        .map(|step| StepRow {
            key: step.number.to_string(),
            what: step.what.clone(),
            busy: false,
            above: step.number > 1,
            below: true,
        })
        .collect();
    rows.push(StepRow {
        key: "busy".into(),
        what: busy,
        busy: true,
        above: !live.steps.is_empty(),
        below: false,
    });
    rows
}

fn push_due(rows: &mut Vec<Row>, due: &[&Due], known: &Known) {
    let next = due.iter().position(|due| !due.skipped);
    let mut before = known.now.at;
    let times = |task: &TaskId| due.iter().filter(|due| due.task == *task).count();
    for (place, one) in due.iter().enumerate() {
        rows.push(Row {
            again_today: times(&one.task) > 1,
            ..coming(one, known, before, Some(place) == next)
        });
        before = one.at;
    }
}

fn push_tomorrow(rows: &mut Vec<Row>, due: &[&Due], known: &Known, over_for_today: bool) {
    if due.is_empty() {
        return;
    }
    rows.push(Row {
        key: "tomorrow".into(),
        kind: "day",
        title: "Tomorrow".into(),
        gap: 10,
        ..Row::default()
    });
    let next = due.iter().position(|due| !due.skipped).filter(|_| over_for_today);
    let mut before = due[0].at;
    for (place, one) in due.iter().take(TOMORROW).enumerate() {
        rows.push(coming(one, known, before, Some(place) == next));
        before = one.at;
    }
    if due.len() > TOMORROW {
        rows.push(Row {
            key: "more".into(),
            kind: "more",
            title: format!("and {} more", number(due.len() - TOMORROW).to_lowercase()),
            ..Row::default()
        });
    }
}

fn coming(due: &Due, known: &Known, before: Timestamp, next: bool) -> Row {
    let now = &known.now;
    let paused = known.is_paused_at(due.at);
    let first = known.upcoming.iter().flatten().find(|other| other.task == due.task && !other.skipped);
    let how = match (due.skipped, due.moved_from) {
        // The service leaves everything out during a pause, and only the end of the pause can take that back.
        _ if paused => "Paused".into(),
        (true, _) => "Will be left out".into(),
        (_, Some(from)) => {
            let from = format!("Put off from {}", now.clock(from));
            now.countdown(due.at).map_or(from.clone(), |soon| format!("{soon}. {from}"))
        }
        _ => now.countdown(due.at).unwrap_or_default(),
    };
    Row {
        // A task that is due every hour has many rows, and one that is put off keeps its own.
        key: format!("due {} {}", due.task.0, due.moved_from.unwrap_or(due.at).as_second()),
        kind: "due",
        time: now.clock(due.at),
        title: due.title.clone(),
        gap: room(Some(before), due.at),
        touched: if due.skipped || paused { "out" } else { "ahead" },
        how,
        at: due.at.to_string(),
        once: format!("Only {}", now.when(due.at)),
        from: first.map(|first| format!("counted from {}", now.when(first.at))).unwrap_or_default(),
        task: due.task.0.clone(),
        next: next && !paused,
        off: due.skipped && !paused,
        moved: due.moved_from.is_some(),
        undo: if due.skipped { "Do it after all" } else { "Back to its time" }.into(),
        later: format!("Puts it off by {}", lasts(u64::from(known.settings().later_minutes) * 60)),
        ..Row::default()
    }
}

/// How much room to leave for the time in which nothing happened. It grows, but ever more slowly.
fn room(before: Option<Timestamp>, at: Timestamp) -> u32 {
    let minutes = before.map_or(0, |before| (at.as_second() - before.as_second()).max(0) / 60);
    ((minutes as f64).sqrt() * 1.7).min(44.0) as u32
}

/// The line is dark as far as the day has come. `ran` is how many rows belong to the past.
fn paint(rows: &mut [Row], ran: usize) {
    let last = rows.len().saturating_sub(1);
    for (place, row) in rows.iter_mut().enumerate() {
        row.above = if place == 0 {
            "none"
        } else if place <= ran {
            "done"
        } else {
            "ahead"
        };
        row.below = if place == last {
            "none"
        } else if place < ran {
            "done"
        } else {
            "ahead"
        };
    }
}

#[cfg(test)]
mod tests;
