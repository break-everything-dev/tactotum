//! What was before today, and what went wrong without anybody having looked at it yet.

use tactotum_core::run::{Outcome, Run};

use super::{Row, ran, went};
use crate::model::known::Known;
use crate::model::tasks::sentence;
use crate::model::time::number;

/// So much of what went wrong is in sight before somebody wants to see all of it.
const MISSED: usize = 3;
/// So many days back one can look. What is older is only there if somebody has kept it.
const BACK: i64 = 14;

/// What went wrong, the newest first.
pub fn missed(known: &Known, all: bool) -> Vec<Row> {
    let shown = known.attention.iter().take(if all { usize::MAX } else { MISSED });
    let row = |run: &Run| Row { time: sentence(&known.now.when(run.started)), ..ran(run, &known.now, None) };
    shown.map(row).collect()
}

/// How much that is.
pub fn missed_title(known: &Known) -> String {
    match known.attention.len() {
        0 => String::new(),
        1 => "One thing did not go as planned".into(),
        count => format!("{} things did not go as planned", number(count)),
    }
}

/// What the button says that brings the rest.
pub fn missed_more(known: &Known, all: bool) -> String {
    match known.attention.len().saturating_sub(MISSED) {
        0 => String::new(),
        _ if all => String::new(),
        count => format!("Show {} more", number(count).to_lowercase()),
    }
}

/// The days before, each in one line, and what was done on those that somebody wants to see.
pub fn push_days(rows: &mut Vec<Row>, known: &Known, open: u32) {
    let now = &known.now;
    let ago = |run: &Run| i64::from((now.today() - now.day_of(run.started)).get_days());
    let mut days: Vec<i64> =
        known.runs.iter().flatten().map(ago).filter(|ago| (1..=BACK).contains(ago)).collect();
    days.sort_unstable();
    days.dedup();
    let shown = days.iter().take(open as usize + 1).enumerate();
    for (place, day) in shown.collect::<Vec<_>>().into_iter().rev() {
        let mut runs: Vec<&Run> = known.runs.iter().flatten().filter(|run| ago(run) == *day).collect();
        runs.sort_by_key(|run| run.started);
        let bad = runs.iter().filter(|run| went(run).trouble).count();
        let good = runs.iter().filter(|run| matches!(run.outcome, Some(Outcome::Done(_)))).count();
        let how = match (good, bad) {
            (0, 0) => "nothing was done".into(),
            (good, 0) => format!("{} done", number(good).to_lowercase()),
            (0, bad) => format!("{} did not work", number(bad).to_lowercase()),
            (good, bad) => {
                format!("{} done, {} did not work", number(good).to_lowercase(), number(bad).to_lowercase())
            }
        };
        let unfolded = place < open as usize;
        rows.push(Row {
            key: format!("past {day}"),
            kind: "past",
            title: format!("{}: {how}", now.day(runs[0].started)),
            touched: if bad > 0 { "failed" } else { "done" },
            open: unfolded,
            back: u32::try_from(place).unwrap_or(0),
            ..Row::default()
        });
        if unfolded {
            let mut before = None;
            for run in runs {
                rows.push(ran(run, now, before));
                before = Some(run.ended.unwrap_or(run.started));
            }
        }
    }
}
