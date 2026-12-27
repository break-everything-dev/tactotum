//! A task while somebody is writing it.

use tactotum_core::task::{Memory, Task, WhenInUse, title_from};
use tactotum_protocol::{Shown, Wish, just_once};

/// How long a task may take, at the least and at the most, in minutes.
pub const MINUTES: (u32, u32) = (1, 120);
/// A task that is being written.
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    /// As it is now.
    pub task: Task,
    /// As it was at the beginning.
    pub(super) before: Task,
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
    /// A time that stands among what there is to do, where nobody looks for it.
    pub wish: Option<Wish>,
    /// The time was taken from there.
    pub taken: bool,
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
            wish: None,
            taken: false,
        }
    }

    /// Takes in whether there is a time in the words that say what to do. Whoever has only just begun with a sentence
    /// has said it to us, so it is taken over; later it is only offered.
    pub fn heard(&mut self, wish: Wish, beginning: bool) {
        self.wish = Some(wish).filter(|wish| !wish.when.is_empty() && self.task.when.trim().is_empty());
        if beginning {
            self.take_wish();
        }
    }

    /// Makes that time the time of the task.
    pub fn take_wish(&mut self) {
        if let Some(wish) = self.wish.take() {
            self.task.instructions = wish.instructions;
            self.task.when = wish.when;
            self.taken = true;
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
                (self.wish, self.taken) = (None, false);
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
