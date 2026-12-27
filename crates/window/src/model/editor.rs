//! Writing a task, and changing one.

use serde::Serialize;
use tactotum_core::task::{Memory, Task, TaskId, WhenInUse, title_from};
use tactotum_protocol::{AppCard, Reading, TaskCard, just_once};

use super::day::went;
use super::draft::{Draft, Guess};
use super::known::Known;
use super::schedule::{is_worth_asking, reading};
use super::tasks::next_times;
use super::time::lasts;

/// So many of the latest runs are listed.
const RUNS: usize = 5;

/// What the page shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct View {
    pub id: String,
    pub heading: String,
    pub new: bool,
    pub changed: bool,
    /// There is something to do in it, and it can be saved.
    pub ready: bool,
    pub saving: bool,
    pub trouble: String,
    pub doubts: Vec<String>,
    pub title: String,
    /// What it will be called without a title.
    pub suggestion: String,
    pub instructions: String,
    pub when: String,
    /// `Every weekday at 07:30`, or what cannot be understood.
    pub reading: String,
    /// `good`, `bad` or `none`
    pub understood: &'static str,
    pub next: String,
    pub notes: Vec<String>,
    /// There is no time, so it never starts by itself.
    pub timeless: bool,
    /// The time that stands in the instructions, in our words, and what to say about it.
    pub offer: String,
    pub offered: String,
    /// The next time, for whoever wants to leave it out, as in a row of the day.
    pub at: String,
    pub once: String,
    pub again_today: bool,
    pub from: String,
    /// What will be left out.
    pub out: String,
    /// A model could be asked what is meant.
    pub askable: bool,
    pub asking: bool,
    /// What a model thinks that is meant, or why it does not know.
    pub means: String,
    pub unknown: String,
    pub enabled: bool,
    pub send: bool,
    pub delete: bool,
    pub memory: &'static str,
    pub notebook: String,
    /// Notebooks that it could share.
    pub notebooks: Vec<Choice>,
    pub in_use: &'static str,
    pub in_use_words: String,
    pub minutes: u32,
    pub minutes_words: String,
    pub film: bool,
    pub phones: Vec<Choice>,
    pub phone: String,
    pub sets: Vec<Choice>,
    pub models: String,
    pub apps: Vec<App>,
    /// `Every app that does not deal with money`, or how many.
    pub apps_words: String,
    /// What it has learned.
    pub way: Vec<String>,
    pub way_words: String,
    pub runs: Vec<Ran>,
    /// How many of the settings that are folded away are not as usual.
    pub unusual: String,
}

/// Something to choose.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Choice {
    pub key: String,
    pub words: String,
}

/// An app that the task may use, or could.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct App {
    pub key: String,
    pub label: String,
    pub on: bool,
}

/// One of its latest runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Ran {
    pub key: String,
    pub touched: &'static str,
    pub when: String,
    pub how: String,
    pub trouble: bool,
}

/// The page. `apps` are those of the phone, as far as they are known.
pub fn view(draft: &Draft, known: &Known, apps: &[AppCard]) -> View {
    let task = &draft.task;
    let card = known.task(&task.id.0).filter(|_| !draft.new);
    // What the service says about a time counts from when it was written: “in 3 minutes” is over one day.
    let reading = match card.filter(|card| card.task.when == task.when) {
        Some(card) => card.reading.clone(),
        None => reading(&task.when, &known.now),
    };
    let skips = Skips::of(&task.id, card, known);
    let usual = known.settings();
    let (memory, notebook) = match &task.memory {
        Memory::Off => ("off", ""),
        Memory::Own => ("own", ""),
        Memory::Shared(name) => ("shared", name.as_str()),
    };
    View {
        id: task.id.0.clone(),
        heading: if !draft.shown.is_empty() {
            "This is how I understood it".into()
        } else if draft.new {
            "A new task".into()
        } else {
            draft.before.title.clone()
        },
        new: draft.new,
        changed: draft.changed(),
        ready: !task.instructions.trim().is_empty() && reading.problem.is_none() && !draft.saving,
        saving: draft.saving,
        trouble: draft.trouble.clone(),
        doubts: draft.doubts.clone(),
        title: task.title.clone(),
        suggestion: title_from(&task.instructions),
        instructions: task.instructions.clone(),
        when: task.when.clone(),
        understood: match () {
            () if reading.problem.is_some() => "bad",
            () if reading.plain.is_empty() => "none",
            () => "good",
        },
        next: when_next(&reading, known),
        timeless: reading.problem.is_none() && reading.plain.is_empty(),
        offer: draft.wish.as_ref().map(|wish| wish.reading.plain.clone()).unwrap_or_default(),
        offered: draft
            .wish
            .as_ref()
            .map(|wish| format!("Your sentence says “{}”. Is that when it should be done?", wish.when))
            .unwrap_or_default(),
        at: skips.at,
        once: skips.once,
        again_today: skips.again_today,
        from: skips.from,
        out: skips.out,
        reading: reading.problem.unwrap_or_else(|| {
            if reading.plain.is_empty() {
                "No time: it never starts by itself, only when you say so.".into()
            } else {
                reading.plain
            }
        }),
        notes: notes(draft.taken, reading.notes),
        askable: draft.guess == Guess::None
            && !known.settings().models.is_empty()
            && !task.when.trim().is_empty()
            && is_worth_asking(&task.when, &known.now),
        asking: matches!(draft.guess, Guess::Asked(_)),
        means: if let Guess::Means(plain) = &draft.guess { plain.clone() } else { String::new() },
        unknown: if let Guess::Unknown(why) = &draft.guess { why.clone() } else { String::new() },
        enabled: task.enabled,
        send: task.allowed.send,
        delete: task.allowed.delete,
        memory,
        notebook: notebook.to_owned(),
        notebooks: shareable(known, &task.id),
        in_use: match task.in_use {
            WhenInUse::Wait => "wait",
            WhenInUse::Skip => "skip",
            WhenInUse::Run => "run",
        },
        in_use_words: in_use_words(task.in_use, usual.in_use_seconds),
        minutes: task.minutes,
        minutes_words: lasts(u64::from(task.minutes) * 60),
        film: task.film,
        phones: phones(known),
        phone: task.phone.as_ref().map(|phone| phone.0.clone()).unwrap_or_default(),
        sets: sets(known),
        models: task.models.clone().unwrap_or_default(),
        apps: apps_of(task, apps),
        apps_words: match task.allowed.apps.len() {
            0 => "Every app that does not deal with money".into(),
            1 => "Only this app".into(),
            count => format!("Only these {count} apps"),
        },
        way: card.map_or_else(|| draft.shown.clone(), |card| card.route.clone()),
        way_words: way_words(draft, card.is_some_and(|card| !card.route.is_empty())),
        runs: runs(known, &task.id, draft.new),
        unusual: unusual(task),
    }
}

fn when_next(reading: &Reading, known: &Known) -> String {
    if reading.next.is_empty() && !reading.plain.is_empty() {
        "This time is over. Write a new one, or start it by hand.".into()
    } else {
        next_times(reading, &known.now, 3)
    }
}

/// What else there is to say about the time.
fn notes(taken: bool, notes: Vec<String>) -> Vec<String> {
    let words = "I have taken this out of your sentence. Look whether I have understood it.";
    taken.then(|| words.to_owned()).into_iter().chain(notes).collect()
}

/// What can be left out, for the button on the page of a task.
#[derive(Default)]
struct Skips {
    at: String,
    once: String,
    again_today: bool,
    from: String,
    out: String,
}

impl Skips {
    fn of(task: &TaskId, card: Option<&TaskCard>, known: &Known) -> Self {
        let now = &known.now;
        let Some(card) = card.filter(|card| card.task.enabled) else { return Self::default() };
        let due: Vec<_> = known.upcoming.iter().flatten().filter(|due| due.task == *task).collect();
        let out: Vec<_> = due.iter().filter(|due| due.skipped).map(|due| now.when(due.at)).collect();
        let out =
            if out.is_empty() { String::new() } else { format!("Will be left out {}.", out.join(" and ")) };
        // What is further away than tomorrow is not in the list of what is due.
        let soon = due.iter().find(|due| !due.skipped).map(|due| due.at);
        let later = card.reading.next.iter().find(|at| due.iter().all(|due| due.at != **at)).copied();
        let Some(at) = soon.or(later) else { return Self { out, ..Self::default() } };
        let today = |at| now.day_of(at) == now.today();
        Self {
            at: at.to_string(),
            once: format!("Only {}", now.when(at)),
            again_today: due.iter().filter(|due| !due.skipped && today(due.at)).count() > 1,
            from: format!("counted from {}", now.when(at)),
            out,
        }
    }
}

/// What is said when a task has been saved.
pub fn after_saving(card: &TaskCard, known: &Known) -> String {
    let title = &card.task.title;
    match card.reading.next.first() {
        _ if !card.task.enabled => format!("“{title}” is saved, and switched off."),
        Some(at) if known.is_paused_at(*at) => {
            format!("“{title}” is saved. At the moment everything is paused.")
        }
        Some(at) => format!("“{title}” is saved. Next: {}.", known.now.when(*at)),
        None => format!("“{title}” is saved. It has no time, so it runs only when you start it."),
    }
}

fn way_words(draft: &Draft, learned: bool) -> String {
    if !draft.shown.is_empty() {
        "This is what it does, just as you have shown it. If you change what there is to do, it finds its own way."
    } else if draft.new {
        "The first time, Tactotum has to find out how this is done, which takes a while. After that it knows the way."
    } else if !learned {
        "It does not know the way yet. The next run finds out."
    } else if draft.task.instructions.trim() != draft.before.instructions.trim() {
        "You have changed what there is to do, so this way will be forgotten when you save."
    } else {
        "This is what it does without asking anybody. If something has changed on the phone, it finds a new way."
    }
    .into()
}

fn in_use_words(in_use: WhenInUse, seconds: u32) -> String {
    match in_use {
        WhenInUse::Wait => {
            format!("It waits until nobody has touched the phone for {}.", lasts(seconds.into()))
        }
        WhenInUse::Skip => "It is left out this time.".into(),
        WhenInUse::Run => "It is done all the same, under your fingers.".into(),
    }
}

fn unusual(task: &Task) -> String {
    let usual = just_once("", None);
    let count = [
        !task.allowed.apps.is_empty(),
        task.phone.is_some(),
        task.in_use != WhenInUse::Wait,
        task.minutes != usual.minutes,
        !task.film,
        task.models.is_some(),
    ]
    .into_iter()
    .filter(|unusual| *unusual)
    .count();
    match count {
        0 => "Apps, phone, models, film: all as usual".into(),
        1 => "One thing here is not as usual".into(),
        count => format!("{count} things here are not as usual"),
    }
}

fn shareable(known: &Known, own: &TaskId) -> Vec<Choice> {
    let books =
        known.notebooks.iter().flatten().map(|card| &card.notebook.name).filter(|name| **name != own.0);
    books.map(|name| Choice { key: name.clone(), words: name.clone() }).collect()
}

fn phones(known: &Known) -> Vec<Choice> {
    let phones: Vec<_> = known.phones.iter().flatten().collect();
    if phones.len() < 2 {
        return Vec::new();
    }
    let any = Choice { key: String::new(), words: "Whichever is connected".into() };
    let named = phones
        .into_iter()
        .map(|card| Choice { key: card.phone.id.0.clone(), words: card.phone.name.clone() });
    std::iter::once(any).chain(named).collect()
}

fn sets(known: &Known) -> Vec<Choice> {
    let settings = known.settings();
    let usual = if settings.models.len() < 2 || settings.usual_models.is_empty() {
        "The usual ones".into()
    } else {
        format!("As usual: {}", settings.usual_models)
    };
    let others = settings.models.keys().map(|name| Choice { key: name.clone(), words: name.clone() });
    std::iter::once(Choice { key: String::new(), words: usual }).chain(others).collect()
}

fn apps_of(task: &Task, apps: &[AppCard]) -> Vec<App> {
    let allowed = &task.allowed.apps;
    let mut rows: Vec<_> = apps
        .iter()
        .filter(|card| card.out_of_bounds.is_none())
        .map(|card| App {
            key: card.app.package.clone(),
            label: if card.app.label.is_empty() { card.app.package.clone() } else { card.app.label.clone() },
            on: allowed.contains(&card.app.package),
        })
        .collect();
    // An app that is not on the phone any more is still in the task.
    let gone = allowed.iter().filter(|package| !rows.iter().any(|row| row.key == **package));
    let gone: Vec<_> =
        gone.map(|package| App { key: package.clone(), label: package.clone(), on: true }).collect();
    rows.extend(gone);
    rows.sort_by_key(|row| (!row.on, row.label.to_lowercase()));
    rows
}

fn runs(known: &Known, task: &TaskId, new: bool) -> Vec<Ran> {
    if new {
        return Vec::new();
    }
    let of_it = known.runs.iter().flatten().filter(|run| run.task.as_ref() == Some(task));
    of_it
        .take(RUNS)
        .map(|run| {
            let went = went(run);
            Ran {
                key: run.id.0.clone(),
                touched: went.touched,
                when: super::tasks::sentence(&known.now.when(run.started)),
                how: went.how,
                trouble: went.trouble,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use tactotum_protocol::Wish;

    use super::*;
    use crate::model::time::Now;

    fn known() -> Known {
        let at = "2026-12-28T10:00:00Z".parse().unwrap();
        Known { now: Now { at, ..Now::default() }, ..Known::default() }
    }

    #[test]
    fn the_time_is_read_while_somebody_writes_it() {
        let mut draft = Draft::new("Turn on the lights");
        draft.write("when", "weekdays at 7:30");
        let page = view(&draft, &known(), &[]);
        assert_eq!(page.reading, "Every weekday at 07:30");
        assert!(page.next.starts_with("Next: tomorrow at 07:30, on Wednesday at 07:30"), "{}", page.next);
        assert!(page.ready);
        draft.write("when", "when the cat sneezes");
        let page = view(&draft, &known(), &[]);
        assert_eq!(page.understood, "bad");
        assert!(!page.ready, "nobody should believe that this will be done");
        draft.write("when", "");
        assert_eq!(view(&draft, &known(), &[]).understood, "none");
    }

    #[test]
    fn a_task_without_a_title_is_called_what_the_page_has_suggested() {
        let draft = Draft::new("Turn on the lights. Then go.");
        assert_eq!(view(&draft, &known(), &[]).suggestion, "Turn on the lights");
        assert_eq!(draft.finished().title, "Turn on the lights");
    }

    #[test]
    fn only_what_somebody_has_written_is_worth_a_question_before_it_is_closed() {
        let mut draft = Draft::new("");
        assert!(!draft.changed());
        draft.write("when", "daily at 8");
        assert!(!draft.changed(), "a time alone is no loss");
        draft.write("instructions", "Water it");
        assert!(draft.changed());
        let saved = Draft::of(draft.finished());
        assert!(!saved.changed());
    }

    #[test]
    fn changing_what_there_is_to_do_costs_the_way_and_says_so() {
        let task = Draft::new("Water it").finished();
        let mut draft = Draft::of(task);
        let words = |draft: &Draft| way_words(draft, true);
        assert!(words(&draft).contains("without asking anybody"));
        draft.write("instructions", "Water it well");
        assert!(words(&draft).contains("forgotten when you save"));
    }

    #[test]
    fn minutes_stay_within_reason() {
        let mut draft = Draft::new("x");
        for (written, kept) in [("0", 1), ("9000", 120), ("abc", 120), ("15", 15)] {
            draft.write("minutes", written);
            assert_eq!(draft.task.minutes, kept, "{written}");
        }
    }

    #[test]
    fn a_time_in_the_sentence_is_taken_over_at_the_beginning_and_offered_later() {
        let wish = || Wish {
            instructions: "Turn off the lamps".into(),
            when: "every weekday at 22:30".into(),
            reading: reading("every weekday at 22:30", &known().now),
        };
        let mut draft = Draft::new("Turn off the lamps every weekday at 22:30");
        draft.heard(wish(), true);
        let page = view(&draft, &known(), &[]);
        assert_eq!(
            (page.instructions.as_str(), page.when.as_str()),
            ("Turn off the lamps", "every weekday at 22:30")
        );
        assert!(page.notes[0].contains("out of your sentence"));

        let mut draft = Draft::new("Turn off the lamps every weekday at 22:30");
        draft.heard(wish(), false);
        let page = view(&draft, &known(), &[]);
        assert_eq!((page.when.as_str(), page.offer.as_str()), ("", "Every weekday at 22:30"));
        assert!(page.timeless);
        draft.write("when", "daily at 8");
        assert_eq!(view(&draft, &known(), &[]).offer, "", "somebody has said when");
        draft.heard(wish(), true);
        assert_eq!(draft.task.when, "daily at 8", "and nobody else says otherwise");
    }

    #[test]
    fn saving_says_when_it_will_be_done_or_that_it_never_will() {
        let mut task = Draft::new("Water it").finished();
        let card = |task: &Task| TaskCard {
            reading: reading(&task.when, &known().now),
            task: task.clone(),
            route: Vec::new(),
            last: None,
            usual_seconds: None,
            problem: None,
        };
        assert!(after_saving(&card(&task), &known()).ends_with("it runs only when you start it."));
        task.when = "every day at 21:00".into();
        assert_eq!(after_saving(&card(&task), &known()), "“Water it” is saved. Next: today at 21:00.");
        task.enabled = false;
        assert!(after_saving(&card(&task), &known()).contains("switched off"));
    }
}
