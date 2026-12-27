//! Writing a task, and changing one.

use serde::Serialize;
use tactotum_core::task::{Memory, Task, TaskId, WhenInUse};
use tactotum_protocol::{AppCard, Shown, just_once};

use super::day::went;
use super::known::Known;
use super::schedule::{is_worth_asking, reading};
use super::tasks::next_times;
use super::time::lasts;

/// How long a task may take, at the least and at the most, in minutes.
pub const MINUTES: (u32, u32) = (1, 120);
/// So many of the latest runs are listed.
const RUNS: usize = 5;

/// A task that is being written.
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    /// As it is now.
    pub task: Task,
    /// As it was at the beginning.
    before: Task,
    /// It has never been saved.
    pub new: bool,
    /// What somebody who shows it should look at again.
    pub doubts: Vec<String>,
    /// How it was shown, if it was.
    pub shown: Vec<String>,
    /// What went wrong when it was last saved.
    pub trouble: String,
    /// It is on its way.
    pub saving: bool,
    /// What a model thinks that the time means.
    pub guess: Guess,
}

/// What a model thinks that somebody means.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Guess {
    /// Nobody has asked it.
    #[default]
    None,
    /// It is thinking about these words.
    Asked(String),
    /// In our words: `Every weekday at 07:30`.
    Means(String),
    /// It does not know either, or could not be asked.
    Unknown(String),
}

impl Draft {
    /// A new one, with what is known about it already.
    pub fn new(instructions: &str) -> Self {
        let mut task = just_once(instructions.trim(), None);
        // A task that somebody takes the trouble to write has manners.
        task.in_use = WhenInUse::Wait;
        Self::from(task, true)
    }

    /// One that is there already.
    pub fn of(task: Task) -> Self {
        Self::from(task, false)
    }

    /// One that somebody has shown. Its id keeps the way with it.
    pub fn shown(shown: Shown) -> Self {
        let mut draft = Self::new(&shown.instructions);
        draft.task.title = shown.title;
        draft.task.id = shown.draft;
        draft.doubts = shown.doubts;
        draft.shown = shown.steps;
        draft
    }

    fn from(task: Task, new: bool) -> Self {
        Self {
            before: task.clone(),
            task,
            new,
            doubts: Vec::new(),
            shown: Vec::new(),
            trouble: String::new(),
            saving: false,
            guess: Guess::None,
        }
    }

    /// Somebody would lose something if it were closed now.
    pub fn changed(&self) -> bool {
        self.task != self.before
            && !(self.new && self.task.instructions.trim().is_empty() && self.task.title.is_empty())
    }

    /// Takes over what somebody has written into a field.
    pub fn write(&mut self, field: &str, words: &str) {
        let task = &mut self.task;
        match field {
            "title" => words.clone_into(&mut task.title),
            "instructions" => words.clone_into(&mut task.instructions),
            "when" => {
                words.clone_into(&mut task.when);
                self.guess = Guess::None;
            }
            "memory" => {
                task.memory = match words {
                    "own" => Memory::Own,
                    "shared" => Memory::Shared(String::new()),
                    _ => Memory::Off,
                };
            }
            "notebook" => task.memory = Memory::Shared(words.to_owned()),
            "in_use" => {
                task.in_use = match words {
                    "skip" => WhenInUse::Skip,
                    "run" => WhenInUse::Run,
                    _ => WhenInUse::Wait,
                };
            }
            "minutes" => {
                let minutes = words.parse().unwrap_or(task.minutes);
                task.minutes = minutes.clamp(MINUTES.0, MINUTES.1);
            }
            "phone" => task.phone = named(words).map(tactotum_core::phone::PhoneId),
            "models" => task.models = named(words),
            _ => {}
        }
    }

    /// Takes over a switch.
    pub fn switch(&mut self, field: &str, on: bool) {
        match field {
            "send" => self.task.allowed.send = on,
            "delete" => self.task.allowed.delete = on,
            "film" => self.task.film = on,
            "enabled" => self.task.enabled = on,
            _ => {}
        }
    }

    /// Lets the task use an app, or no longer. Without any it may use them all.
    pub fn allow(&mut self, package: &str, allowed: bool) {
        let apps = &mut self.task.allowed.apps;
        apps.retain(|app| app != package);
        if allowed {
            apps.push(package.to_owned());
        }
    }

    /// The task as it is saved. Without a title it gets the beginning of what there is to do.
    pub fn finished(&self) -> Task {
        let mut task = self.task.clone();
        task.title = task.title.trim().to_owned();
        task.instructions = task.instructions.trim().to_owned();
        if task.title.is_empty() {
            task.title = title_from(&task.instructions);
        }
        task
    }
}

fn named(words: &str) -> Option<String> {
    Some(words.to_owned()).filter(|words| !words.is_empty())
}

/// The first few words, as a title.
fn title_from(instructions: &str) -> String {
    const LONGEST: usize = 48;
    let first = instructions.lines().next().unwrap_or_default();
    let first = first.split(['.', ';', ':']).next().unwrap_or_default().trim();
    let mut title = String::new();
    for word in first.split_whitespace() {
        if !title.is_empty() && title.chars().count() + word.chars().count() >= LONGEST {
            title.push('…');
            break;
        }
        if !title.is_empty() {
            title.push(' ');
        }
        title.push_str(word);
    }
    title
}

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
    let reading = reading(&task.when, &known.now);
    let card = known.task(&task.id.0).filter(|_| !draft.new);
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
        next: next_times(&reading, &known.now, 3),
        reading: reading.problem.unwrap_or_else(|| {
            if reading.plain.is_empty() {
                "Without a time it is done only when you say so.".into()
            } else {
                reading.plain
            }
        }),
        notes: reading.notes,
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
    let usual = if settings.usual_models.is_empty() {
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
    fn a_task_without_a_title_is_called_after_what_there_is_to_do() {
        let title = |words: &str| Draft::new(words).finished().title;
        assert_eq!(title("Turn on the lights. Then go."), "Turn on the lights");
        assert_eq!(
            title("Open the weather and tell me in one sentence what it will be like until tonight"),
            "Open the weather and tell me in one sentence…"
        );
        assert_eq!(title("إطفاء الأنوار"), "إطفاء الأنوار");
        let long = "x".repeat(300);
        assert_eq!(title(&long), long, "a single word is never cut in pieces");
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
}
