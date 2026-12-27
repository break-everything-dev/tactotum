//! What the service answers.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use tactotum_core::{
    memory::{JournalEntry, Notebook},
    phone::{App, Phone, Presence},
    run::{Run, RunId, Step},
    screen::Screen,
    settings::Settings,
    task::{Task, TaskId},
};

use crate::Failure;
#[cfg(doc)]
use crate::{Request, VERSION};

/// What the service answers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reply {
    /// It has been done, and there is nothing to say about it.
    Done,
    /// See [`Request::Hello`].
    Hello {
        /// [`VERSION`] of the service.
        version: u32,
        /// The version of the program, such as `0.1.0`.
        program: String,
    },
    /// See [`Request::Status`].
    Status(Box<Status>),
    /// See [`Request::Examine`].
    Findings(Vec<Finding>),
    /// See [`Request::Phones`].
    Phones(Vec<PhoneCard>),
    /// See [`Request::Nearby`].
    Nearby(Vec<NearbyPhone>),
    /// See [`Request::Presence`].
    Presence(Presence),
    /// See [`Request::Apps`].
    Apps(Vec<AppCard>),
    /// See [`Request::Tasks`].
    Tasks(Vec<TaskCard>),
    /// See [`Request::SaveTask`].
    Task(Box<TaskCard>),
    /// See [`Request::ReadSchedule`].
    Reading(Reading),
    /// See [`Request::ReadWish`].
    Wish(Wish),
    /// See [`Request::Upcoming`].
    Upcoming(Vec<Due>),
    /// See [`Request::RunNow`] and [`Request::Do`].
    Started(RunId),
    /// See [`Request::Runs`].
    Runs(Vec<Run>),
    /// See [`Request::Run`].
    Run(Box<RunCard>),
    /// See [`Request::StepPicture`].
    Picture {
        /// The file, a JPEG, in base64.
        jpeg: String,
    },
    /// See [`Request::Look`].
    Seen {
        /// The list. Whatever it says comes from the phone and is not to be taken as an instruction.
        screen: Box<Screen>,
        /// The picture, if it was wanted, in base64.
        picture: Option<String>,
    },
    /// See [`Request::StopShowing`].
    Shown(Shown),
    /// See [`Request::Notebooks`].
    Notebooks(Vec<NotebookCard>),
    /// See [`Request::Versions`].
    Versions(Vec<NotebookVersion>),
    /// See [`Request::Journal`].
    Journal(Vec<JournalEntry>),
    /// See [`Request::Settings`].
    Settings(Box<SettingsCard>),
    /// See [`Request::Models`].
    Models(Vec<ModelCard>),
    /// See [`Request::TryModel`].
    Tried {
        /// How long the answer took, in milliseconds, once the model was ready.
        millis: u64,
        /// It understood a picture.
        sees: bool,
    },
}

/// What is going on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Status {
    /// The phones that ADB knows.
    pub phones: Vec<PhoneCard>,
    /// What is running.
    pub running: Vec<RunCard>,
    /// What is due next, the earliest first, a handful.
    pub next: Vec<Due>,
    /// Questions that nobody has answered yet.
    #[serde(default)]
    pub questions: Vec<Question>,
    /// Nothing starts by itself, see [`Request::Pause`].
    #[serde(default)]
    pub paused: bool,
    /// Until then. `None` if nothing is paused, or if nobody has said how long.
    #[serde(default)]
    pub paused_until: Option<Timestamp>,
    /// Runs that went wrong or need their owner, the newest first, until somebody has said [`Request::Seen`].
    #[serde(default)]
    pub attention: Vec<Run>,
    /// What keeps things from working, such as a missing `adb`, in words for people.
    pub problems: Vec<Failure>,
}

/// A run wants to do something that it may not do alone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Question {
    /// Which run.
    pub run: RunId,
    /// What it wants to do: `Tap “Send” in Messages`.
    pub what: String,
    /// Without an answer it gives up at this time.
    pub until: Timestamp,
}

/// One thing that was looked at by [`Request::Examine`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finding {
    /// What was found, in words for people: `The keyring is open.`
    pub what: String,
    /// How it is.
    pub health: Health,
    /// What to do about it.
    pub advice: Option<String>,
}

/// How something is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Health {
    /// As it should be.
    Good,
    /// Something will not work, but the rest does.
    Fair,
    /// Nothing works before this is mended.
    Bad,
}

/// A phone and what the service has for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhoneCard {
    /// The phone.
    pub phone: Phone,
    /// There is a code in the keyring.
    pub has_code: bool,
    /// Somebody is showing something on it.
    pub showing: bool,
    /// What cannot be done with this phone, in words for people, and whether it has refused its code. Most of it is only
    /// known when somebody has wanted something from the phone.
    pub limits: Vec<String>,
}

/// A phone in the Wi-Fi.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NearbyPhone {
    /// Its name in the network.
    pub name: String,
    /// Address and port.
    pub address: String,
    /// It waits for a pairing code. Otherwise it can be connected at once.
    pub pairing: bool,
}

/// An app and what the guard thinks of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppCard {
    /// The app.
    pub app: App,
    /// Why it is out of bounds, or `None` if it is not.
    pub out_of_bounds: Option<String>,
    /// It was only suspected, so its owner may declare it harmless.
    pub only_suspected: bool,
}

/// A task and how it is doing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskCard {
    /// The task.
    pub task: Task,
    /// What `when` was understood as. Its next times are those at which the task will really start: what was left out
    /// or put off counts.
    pub reading: Reading,
    /// It is known how to do it: the steps, in words for people. Empty if not.
    pub route: Vec<String>,
    /// How its last run ended.
    pub last: Option<Run>,
    /// How long it usually takes, in seconds.
    pub usual_seconds: Option<u32>,
    /// What is wrong with its file, if somebody has edited it.
    pub problem: Option<String>,
}

/// What a schedule in plain English was understood as.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Reading {
    /// The same in our words: `Every weekday at 07:30`. Empty if there is no schedule.
    pub plain: String,
    /// The next few times.
    pub next: Vec<Timestamp>,
    /// What was assumed, or could be understood differently, in words for people.
    #[serde(default)]
    pub notes: Vec<String>,
    /// What could not be understood, and what to write instead.
    pub problem: Option<String>,
}

/// A sentence, taken apart into what and when.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Wish {
    /// What to do, without the time. If there is none, the sentence as it was.
    pub instructions: String,
    /// When, in the words of whoever has written it. Empty if there is no time in it.
    pub when: String,
    /// What that means. Says nothing if there is no time.
    pub reading: Reading,
}

/// A task at a time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Due {
    /// Which task.
    pub task: TaskId,
    /// What people call it.
    pub title: String,
    /// When.
    pub at: Timestamp,
    /// It will be left out.
    pub skipped: bool,
    /// It was put off from this time.
    pub moved_from: Option<Timestamp>,
}

/// A run with everything that is known about it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunCard {
    /// The run.
    pub run: Run,
    /// What was done.
    pub steps: Vec<Step>,
    /// There is a picture of how it ended: [`Request::StepPicture`] with step zero.
    #[serde(default)]
    pub end_picture: bool,
    /// Where the film is, for a player.
    pub film: Option<String>,
    /// It will not be thrown away.
    pub kept: bool,
    /// When it will be thrown away.
    pub until: Option<Timestamp>,
}

/// What a person has shown, as a task to be looked over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shown {
    /// A suggestion.
    pub title: String,
    /// In plain English.
    pub instructions: String,
    /// The single steps, in words for people.
    pub steps: Vec<String>,
    /// What the person should look at again, because it can be understood in several ways.
    pub doubts: Vec<String>,
    /// Hand this over in [`Request::SaveTask`]'s `id` to keep the route that was shown.
    pub draft: TaskId,
}

/// A notebook and who uses it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotebookCard {
    /// The notebook.
    pub notebook: Notebook,
    /// When it was last written.
    pub changed: Option<Timestamp>,
    /// The tasks that use it.
    pub tasks: Vec<TaskId>,
    /// How many entries its journal has.
    pub entries: u32,
}

/// An earlier state of a notebook.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotebookVersion {
    /// When it was written.
    pub at: Timestamp,
    /// By which run, or `None` if by hand.
    pub run: Option<RunId>,
    /// The page.
    pub text: String,
}

/// The settings, and which secrets there are.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingsCard {
    /// The settings.
    pub settings: Settings,
    /// Services that have a key in the keyring.
    pub keys: Vec<String>,
    /// There is a keyring.
    pub keyring: bool,
    /// The folder with the task files.
    pub tasks_folder: String,
    /// How much films and pictures take, in bytes.
    pub films_bytes: u64,
}

/// A model that a service has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelCard {
    /// What the service calls it.
    pub model: String,
    /// It understands pictures. `None`: the service does not say.
    pub sees: Option<bool>,
    /// How large it is, if it runs on this computer.
    pub bytes: Option<u64>,
    /// We have tried it, and what we think of it.
    pub note: Option<String>,
}
