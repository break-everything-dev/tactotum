//! What clients can want.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use tactotum_core::{
    gesture::Gesture,
    memory::Notebook,
    phone::PhoneId,
    run::RunId,
    screen::Generation,
    settings::{ModelChoice, Settings},
    task::{Allowed, Task, TaskId},
};

#[cfg(doc)]
use crate::{Due, News, Reply, RunCard, Status, VERSION, mirror};
#[cfg(doc)]
use tactotum_core::screen::Screen;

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
        /// Until then. After that, everything starts by itself again. `None`: until somebody says so.
        #[serde(default)]
        until: Option<Timestamp>,
    },
    /// The owner has seen that a run went wrong, so it is not in [`Status::attention`] any more.
    Seen {
        /// Which run. `None`: all of them.
        run: Option<RunId>,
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
    /// Take the time out of a sentence that says what and when. Answered with [`Reply::Wish`], quickly enough to ask at
    /// every letter. Nothing is guessed: if it is not clear that a time is meant for the task and not for something in
    /// it, there is none.
    ReadWish {
        /// Such as `Turn off the lamps every weekday at 22:30`.
        text: String,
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
        /// Only this time, as [`Due::at`] says it. `None`: everything.
        #[serde(default)]
        at: Option<Timestamp>,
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
    /// The picture from just before a step, or of how it ended. Answered with [`Reply::Picture`].
    StepPicture {
        /// Which run.
        run: RunId,
        /// Which step. Zero: the end, see [`RunCard::end_picture`].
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
        /// What its author has seen: [`Screen::look`] of an answer to [`Request::Look`]. If what was meant is not there
        /// any more, or something else lies at its place, it is refused. Needed for nodes, whose numbers belong to it.
        #[serde(default)]
        look: Option<u64>,
        /// What it may do. `None`: a person does it and has decided for themselves. Programs that act for a person
        /// have to say what they were allowed, and send only what they have written themselves over the same connection.
        /// Money is out of bounds for everybody.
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
    /// Exactly this time, as [`Due::at`] says it.
    At(Timestamp),
}
