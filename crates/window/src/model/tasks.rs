//! The directory of tasks.

use std::cmp::Reverse;

use jiff::Timestamp;
use serde::Serialize;
use tactotum_protocol::{Reading, TaskCard};

use super::day::went;
use super::known::Known;
use super::time::{Now, counted, lasts};

/// In which order the tasks stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Order {
    /// What is due next comes first.
    #[default]
    Next,
    /// By title.
    Title,
    /// What was done last comes first.
    Latest,
}

impl Order {
    /// The names by which the page knows them.
    pub fn named(name: &str) -> Self {
        match name {
            "title" => Self::Title,
            "latest" => Self::Latest,
            _ => Self::Next,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Next => "next",
            Self::Title => "title",
            Self::Latest => "latest",
        }
    }
}

/// What the page shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct View {
    pub loaded: bool,
    /// There is not a single task yet.
    pub empty: bool,
    /// `8 tasks, 1 switched off`, or what a search has found.
    pub count: String,
    pub order: &'static str,
    /// There are so many that one wants to search.
    pub many: bool,
    pub rows: Vec<Row>,
}

/// One task.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Row {
    pub key: String,
    pub title: String,
    /// When, in our words.
    pub when: String,
    /// The next time.
    pub next: String,
    /// The sign of its last run, or `ahead` if there was none.
    pub touched: &'static str,
    /// How the last run went.
    pub last: String,
    /// Something is wrong with it, or went wrong the last time.
    pub trouble: bool,
    pub on: bool,
    /// It has a time, and can be switched on and off.
    pub timed: bool,
    /// It is being done at this moment.
    pub running: bool,
}

/// The directory, with what contains `search`.
pub fn view(known: &Known, search: &str, order: Order) -> View {
    let tasks = known.tasks.as_deref().unwrap_or_default();
    let words: Vec<String> = search.split_whitespace().map(str::to_lowercase).collect();
    let mut found: Vec<&TaskCard> = tasks.iter().filter(|card| contains(card, &words)).collect();
    match order {
        // What is not due at all comes last.
        Order::Next => {
            found.sort_by_key(|card| (due(card).is_none(), due(card), card.task.title.to_lowercase()));
        }
        Order::Title => found.sort_by_key(|card| card.task.title.to_lowercase()),
        Order::Latest => found.sort_by_key(|card| Reverse(card.last.as_ref().map(|run| run.started))),
    }
    let off = tasks.iter().filter(|card| !card.task.enabled && !card.reading.plain.is_empty()).count();
    View {
        loaded: known.tasks.is_some(),
        empty: known.tasks.is_some() && tasks.is_empty(),
        count: if !words.is_empty() {
            match found.len() {
                0 => format!("No task contains “{}”.", search.trim()),
                count => format!(
                    "{count} of {} contain “{}”",
                    counted(tasks.len(), "task", "tasks"),
                    search.trim()
                ),
            }
        } else if off > 0 {
            format!("{}, {off} switched off", counted(tasks.len(), "task", "tasks"))
        } else {
            counted(tasks.len(), "task", "tasks")
        },
        order: order.name(),
        many: tasks.len() > 5,
        rows: found.into_iter().map(|card| row(card, known)).collect(),
    }
}

fn contains(card: &TaskCard, words: &[String]) -> bool {
    let text =
        format!("{} {} {}", card.task.title, card.task.instructions, card.reading.plain).to_lowercase();
    words.iter().all(|word| text.contains(word))
}

fn due(card: &TaskCard) -> Option<Timestamp> {
    card.reading.next.first().copied().filter(|_| card.task.enabled)
}

fn row(card: &TaskCard, known: &Known) -> Row {
    let now = &known.now;
    let went = card.last.as_ref().map(went);
    let running = known.live.iter().any(|live| live.run.task.as_ref() == Some(&card.task.id));
    let last = match (&went, &card.last) {
        _ if running => "Going on".into(),
        (Some(went), Some(run)) => {
            let day = now.day(run.started);
            let day = if matches!(day.as_str(), "Today" | "Yesterday") {
                day.to_lowercase()
            } else {
                format!("on {day}")
            };
            let how = if went.touched == "done" { "Done" } else { &went.how };
            let usual = card.usual_seconds.map(|usual| format!(", takes about {}", lasts(usual.into())));
            format!("{how} {day}{}", usual.filter(|_| went.touched == "done").unwrap_or_default())
        }
        _ => "Not done yet".into(),
    };
    Row {
        key: card.task.id.0.clone(),
        title: card.task.title.clone(),
        when: when(&card.reading, card.problem.as_deref()),
        next: match due(card) {
            Some(due) => sentence(&now.when(due)),
            None if card.reading.plain.is_empty() => "Has no time".into(),
            None if !card.task.enabled => "Switched off".into(),
            // Such as “in 3 minutes”, once they are over.
            None if card.reading.problem.is_none() => "Its time is over".into(),
            None => String::new(),
        },
        touched: if running { "now" } else { went.as_ref().map_or("ahead", |went| went.touched) },
        last,
        trouble: card.problem.is_some()
            || card.reading.problem.is_some()
            || went.is_some_and(|went| went.trouble),
        // Without a time nothing is switched off, only waiting.
        on: card.task.enabled || card.reading.plain.is_empty(),
        timed: !card.reading.plain.is_empty() || card.reading.problem.is_some(),
        running,
    }
}

/// When a task is due, or what is wrong.
pub fn when(reading: &Reading, problem: Option<&str>) -> String {
    match (problem, &reading.problem) {
        (Some(problem), _) => problem.to_owned(),
        (_, Some(problem)) => problem.clone(),
        _ if reading.plain.is_empty() => "Never by itself, only when you start it".into(),
        _ => reading.plain.clone(),
    }
}

/// The same with a capital.
pub fn sentence(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

/// What the page says about the next few times: `Next: tomorrow at 07:30, on Tuesday at 07:30`.
pub fn next_times(reading: &Reading, now: &Now, most: usize) -> String {
    let times: Vec<_> = reading.next.iter().take(most).map(|at| now.when(*at)).collect();
    if times.is_empty() { String::new() } else { format!("Next: {}", times.join(", ")) }
}

#[cfg(test)]
mod tests {
    use tactotum_core::task::TaskId;
    use tactotum_protocol::just_once;

    use super::*;

    fn card(title: &str, next: Option<&str>) -> TaskCard {
        let mut task = just_once("Do it with care", None);
        task.id = TaskId(title.to_lowercase());
        task.title = title.into();
        let reading = Reading {
            plain: "Every day at 07:30".into(),
            next: next.map(|at| at.parse().unwrap()).into_iter().collect(),
            ..Reading::default()
        };
        TaskCard { task, reading, route: vec![], last: None, usual_seconds: None, problem: None }
    }

    fn known(cards: Vec<TaskCard>) -> Known {
        Known { tasks: Some(cards), ..Known::default() }
    }

    fn titles(view: &View) -> Vec<&str> {
        view.rows.iter().map(|row| row.title.as_str()).collect()
    }

    #[test]
    fn the_next_one_is_on_top_and_those_without_a_time_at_the_end() {
        let mut off = card("Off", Some("2026-01-01T00:00:00Z"));
        off.task.enabled = false;
        let cards = vec![
            card("Late", Some("2026-03-01T00:00:00Z")),
            card("Never", None),
            off,
            card("Soon", Some("2026-02-01T00:00:00Z")),
        ];
        let known = known(cards);
        assert_eq!(titles(&view(&known, "", Order::Next)), ["Soon", "Late", "Never", "Off"]);
        assert_eq!(titles(&view(&known, "", Order::Title)), ["Late", "Never", "Off", "Soon"]);
        assert_eq!(view(&known, "", Order::Next).count, "4 tasks, 1 switched off");
    }

    #[test]
    fn a_search_looks_into_titles_and_instructions_for_all_words() {
        let known = known(vec![card("Evening lights", None), card("Garden", None)]);
        assert_eq!(titles(&view(&known, "care LIGHTS", Order::Next)), ["Evening lights"]);
        assert_eq!(view(&known, "lighthouse", Order::Next).count, "No task contains “lighthouse”.");
    }

    #[test]
    fn what_is_wrong_with_a_file_stands_where_the_time_would() {
        let mut broken = card("Broken", None);
        broken.problem = Some("Line 3 is not finished.".into());
        let view = view(&known(vec![broken]), "", Order::Next);
        assert_eq!(view.rows[0].when, "Line 3 is not finished.");
        assert!(view.rows[0].trouble);
    }
}
