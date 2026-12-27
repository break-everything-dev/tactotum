//! What the service and its clients say to each other.
//!
//! A client connects to a local socket, at [`address`], and sends one JSON object per line, a [`Call`]. The
//! service answers with one line for each, a [`Line::Reply`] with the same number, in any order. After
//! [`Request::Subscribe`] it also sends [`Line::News`] whenever something happens.
//!
//! [`Request::Mirror`] turns the connection into a stream of the phone's screen, see [`mirror`].

pub mod mirror;
mod place;

pub use place::{address, home, window_address};

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use tactotum_core::{
    gesture::Gesture,
    memory::{JournalEntry, Notebook},
    phone::{App, Phone, PhoneId, Presence},
    run::{Run, RunId, Step},
    screen::{Generation, Screen},
    settings::{ModelChoice, Settings},
    task::{Allowed, Memory, Task, TaskId},
};

/// Changes when an older client would misunderstand something.
pub const VERSION: u32 = 1;

/// A request with a number, to find the answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Call {
    /// Chosen by the client.
    pub id: u64,
    /// What it wants.
    pub request: Request,
}

/// One line from the service.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Line {
    /// The answer to a call.
    Reply {
        /// The number of the call.
        id: u64,
        /// The answer, or what went wrong.
        result: Result<Reply, Failure>,
    },
    /// Something has happened.
    News(News),
}

/// What went wrong, in words for people.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[error("{what}")]
pub struct Failure {
    /// What happened.
    pub what: String,
    /// What can be done about it.
    pub hint: Option<String>,
}

/// What a client can want.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Request {
    /// The first thing that is said. Answered with [`Reply::Hello`].
    Hello {
        /// [`VERSION`] of the client.
        version: u32,
    },
    /// From now on, send [`News`]. Answered with [`Reply::Status`], so that nothing is missed in between.
    Subscribe,
    /// What is going on. Answered with [`Reply::Status`].
    Status,
    /// Look whether everything that is needed is there. Answered with [`Reply::Findings`]. May take a while, since it
    /// asks the model something.
    Examine,
    /// End the service, after stopping what is running.
    Quit,
    /// Start nothing by itself from now on, or do so again. What is running goes on, and whatever is wanted by
    /// hand is still done.
    Pause {
        /// Start nothing.
        paused: bool,
    },

    /// The phones that ADB knows. Answered with [`Reply::Phones`].
    Phones,
    /// Phones in the Wi-Fi that offer to be paired or connected. Answered with [`Reply::Nearby`].
    Nearby,
    /// Pair with a phone, with the code that it shows. Answered with [`Reply::Done`].
    Pair {
        /// Address and port that the phone shows beside the code.
        address: String,
        /// The six digits.
        code: String,
    },
    /// Connect by Wi-Fi. Answered with [`Reply::Done`].
    Connect {
        /// Address and port.
        address: String,
    },
    /// Give up a connection by Wi-Fi.
    Disconnect {
        /// Which phone.
        phone: PhoneId,
    },
    /// What a phone is doing. Answered with [`Reply::Presence`].
    Presence {
        /// Which phone.
        phone: PhoneId,
    },
    /// The apps on a phone, with what the guard thinks of them. Answered with [`Reply::Apps`].
    Apps {
        /// Which phone.
        phone: PhoneId,
    },
    /// Put the code that unlocks a phone into the keyring.
    SetCode {
        /// Which phone.
        phone: PhoneId,
        /// The code. Never written anywhere else.
        code: UnlockCode,
    },
    /// Remove the code of a phone from the keyring.
    ForgetCode {
        /// Which phone.
        phone: PhoneId,
    },
    /// Lock the phone and unlock it again, to see whether it works.
    TryUnlock {
        /// Which phone.
        phone: PhoneId,
    },

    /// All tasks. Answered with [`Reply::Tasks`].
    Tasks,
    /// Keep a task, a new one or a changed one. An empty id gets one from the title. Answered with [`Reply::Task`].
    SaveTask(Task),
    /// Delete a task with its route, and with its notebook if nobody shares it.
    DeleteTask {
        /// Which one.
        task: TaskId,
    },
    /// What a schedule in plain English means. Answered with [`Reply::Reading`].
    ReadSchedule {
        /// Such as `every weekday at 7:30`.
        when: String,
    },
    /// Have a model say in our words what a schedule means that [`Request::ReadSchedule`] did not understand. Takes as
    /// long as a model does. Answered with [`Reply::Reading`]; if its owner agrees, `plain` is what has to be saved.
    InterpretSchedule {
        /// What somebody has written.
        when: String,
    },
    /// What is due in the days to come. Answered with [`Reply::Upcoming`].
    Upcoming {
        /// How many days.
        days: u32,
    },
    /// Leave a task out.
    Skip {
        /// Which one.
        task: TaskId,
        /// How often.
        how: Skip,
    },
    /// Take back what was said with [`Request::Skip`] or [`Request::Later`].
    Unskip {
        /// Which task.
        task: TaskId,
    },
    /// Put off the next time that a task is due.
    Later {
        /// Which one.
        task: TaskId,
        /// By how much. `None`: as in the settings.
        minutes: Option<u32>,
    },
    /// Forget how a task was done. The next run works it out again.
    ForgetRoute {
        /// Which task.
        task: TaskId,
    },

    /// Run a task now. Answered with [`Reply::Started`].
    RunNow {
        /// Which one.
        task: TaskId,
    },
    /// Do something just once. Answered with [`Reply::Started`].
    Do {
        /// What to do and how. The id, the title and the schedule are ignored.
        task: Task,
    },
    /// Stop a run.
    Stop {
        /// Which one.
        run: RunId,
    },
    /// The answer to [`News::Asks`]. Everybody else hears [`News::Answered`].
    Answer {
        /// Which run has asked.
        run: RunId,
        /// It may.
        yes: bool,
    },
    /// Runs, the newest first. Answered with [`Reply::Runs`].
    Runs {
        /// Only of this task.
        task: Option<TaskId>,
        /// At most this many.
        limit: u32,
        /// Only older ones than this.
        before: Option<RunId>,
    },
    /// One run with its steps. Answered with [`Reply::Run`].
    Run {
        /// Which one.
        run: RunId,
    },
    /// Do not throw a run away when its time has come, or do.
    Keep {
        /// Which one.
        run: RunId,
        /// Keep it.
        keep: bool,
    },
    /// Throw a run away now, with its film.
    DeleteRun {
        /// Which one.
        run: RunId,
    },
    /// The picture from just before a step. Answered with [`Reply::Picture`].
    StepPicture {
        /// Which run.
        run: RunId,
        /// Which step.
        step: u32,
    },

    /// Watch what a person does on the phone, to make a task of it.
    StartShowing {
        /// Which phone.
        phone: PhoneId,
    },
    /// The person has finished. Answered with [`Reply::Shown`].
    StopShowing {
        /// Which phone.
        phone: PhoneId,
    },
    /// Forget what was shown.
    CancelShowing {
        /// Which phone.
        phone: PhoneId,
    },
    /// Show the phone's screen here. Answered with [`Reply::Done`]; from then on the connection carries
    /// [`mirror`] frames and nothing else.
    Mirror {
        /// Which phone.
        phone: PhoneId,
        /// The longer side of the picture, at most.
        longest: u32,
        /// The client can decode H.264. Otherwise it wants whole pictures, a few each second.
        #[serde(default)]
        h264: bool,
    },
    /// Do something by hand. Goes past the guard like everything else.
    Touch {
        /// Which phone.
        phone: PhoneId,
        /// What to do.
        gesture: Gesture,
        /// The screen that it is meant for. `None`: whatever is there now.
        seen: Option<Generation>,
        /// The look that the numbers of its nodes come from: [`Screen::look`] of an answer to [`Request::Look`].
        /// Needed for nodes, and no use for places.
        #[serde(default)]
        look: Option<u64>,
        /// What it may do. `None`: a person does it and has decided for themselves. Programs that act for a person
        /// have to say what they were allowed. Money is out of bounds for everybody.
        #[serde(default)]
        allowed: Option<Allowed>,
    },
    /// What is on the screen now, as a list and perhaps as a picture. Answered with [`Reply::Seen`]. Refused where
    /// money is.
    Look {
        /// Which phone.
        phone: PhoneId,
        /// The longer side of the picture, at most. `None`: no picture.
        picture: Option<u32>,
    },
    /// Wake a phone and unlock it, to do something by hand.
    Wake {
        /// Which phone.
        phone: PhoneId,
    },
    /// Turn the screen of a phone off and lock it.
    Lock {
        /// Which phone.
        phone: PhoneId,
    },

    /// All notebooks. Answered with [`Reply::Notebooks`].
    Notebooks,
    /// Write a notebook by hand.
    WriteNotebook(Notebook),
    /// Delete a notebook and its journal.
    DeleteNotebook {
        /// Its name.
        name: String,
    },
    /// Earlier versions of a notebook, the newest first. Answered with [`Reply::Versions`].
    Versions {
        /// Its name.
        name: String,
    },
    /// Entries of a journal, the newest first, or the best matches first. Answered with [`Reply::Journal`].
    Journal {
        /// The name of the notebook that it belongs to.
        name: String,
        /// What to search for. Empty: everything.
        search: String,
        /// At most this many.
        limit: u32,
    },

    /// Answered with [`Reply::Settings`].
    Settings,
    /// Change the settings.
    SaveSettings(Box<Settings>),
    /// Which models a service has. Answered with [`Reply::Models`].
    Models {
        /// The name of the service in the settings.
        service: String,
    },
    /// Put the key of a service into the keyring.
    SetKey {
        /// The name of the service in the settings.
        service: String,
        /// The key. Never written anywhere else.
        key: Secret,
    },
    /// Remove the key of a service from the keyring.
    ForgetKey {
        /// The name of the service in the settings.
        service: String,
    },
    /// Ask a model something small and say how long it took. Answered with [`Reply::Tried`].
    TryModel(ModelChoice),
}

/// Something that must not be seen in a log. It is wiped from memory when it is dropped.
#[derive(Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Secret(pub String);

impl Drop for Secret {
    fn drop(&mut self) {
        zeroize::Zeroize::zeroize(&mut self.0);
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(…)")
    }
}

/// What unlocks a phone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnlockCode {
    /// Digits.
    Pin(Secret),
    /// Anything that can be typed.
    Password(Secret),
    /// The dots of a pattern in order, counted from 1 in the upper left corner: `1478`.
    Pattern(Secret),
}

/// How often to leave a task out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Skip {
    /// Until midnight.
    Today,
    /// The next so many times.
    Next(u32),
}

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
    /// What cannot be done with this phone, in words for people. Empty until somebody has wanted something from it.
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

/// Something that has happened.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum News {
    /// Phones came or went, or a phone changed.
    Phones(Vec<PhoneCard>),
    /// Tasks have changed. Ask again.
    Tasks,
    /// What is due has changed.
    Next(Vec<Due>),
    /// A task is about to start.
    Soon(Due),
    /// A run has begun.
    Began(Box<Run>),
    /// A run does something at the moment, such as `Unlocking the phone` or `Asking the model`.
    Busy {
        /// Which run.
        run: RunId,
        /// What it does.
        what: String,
    },
    /// A run has done a step.
    Step {
        /// Which run.
        run: RunId,
        /// The step.
        step: Box<Step>,
    },
    /// A run wants to do something that it may not do alone. Answer with [`Request::Answer`].
    Asks(Question),
    /// A question needs no answer any more: somebody has given one, or the run is over.
    Answered {
        /// Which run had asked.
        run: RunId,
    },
    /// Nothing starts by itself any more, or things do again.
    Paused(bool),
    /// A person who shows how something is done, see [`Request::StartShowing`], has done a step.
    Saw {
        /// On which phone.
        phone: PhoneId,
        /// What they did, in words for people: `Tapped “Play”`.
        what: String,
    },
    /// A run is over.
    Ended(Box<Run>),
    /// Notebooks have changed. Ask again.
    Notebooks,
    /// The settings have changed. Ask again.
    Settings,
    /// Something that the owner should know, in words for people.
    Problem(Failure),
}

/// A task that is done just once, with everything else as usual.
pub fn just_once(instructions: &str, phone: Option<PhoneId>) -> Task {
    Task {
        id: TaskId::default(),
        title: String::new(),
        instructions: instructions.to_owned(),
        when: String::new(),
        enabled: true,
        phone,
        memory: Memory::Off,
        allowed: Allowed::default(),
        in_use: tactotum_core::task::WhenInUse::Run,
        minutes: 10,
        film: true,
        models: None,
    }
}
