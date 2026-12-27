//! Writing a task, and changing one.

use core::pin::Pin;

use cxx_qt::{CxxQtType as _, Threading as _};
use cxx_qt_lib::{QString, QVariant};
use tactotum_core::task::TaskId;
use tactotum_protocol::{AppCard, Reply, Request, Skip};

use super::day::{leave_out, leave_out_at};
use super::shows_a_view;
use crate::hub::{Answer, hub};
use crate::model::draft::{Draft, Guess};
use crate::model::editor::{View, after_saving, view};
use crate::model::shell::say;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QVariant, view, READ, NOTIFY)]
        type Editor = super::EditorRust;

        /// It has been saved.
        #[qsignal]
        fn saved(self: Pin<&mut Editor>, task: QString);
        /// It has been deleted.
        #[qsignal]
        fn deleted(self: Pin<&mut Editor>);

        /// Begins to change a task, or a new one with these words in it if there is no `task`.
        #[qinvokable]
        fn open(self: Pin<&mut Editor>, task: &QString, words: &QString);
        /// Begins with what somebody has just shown.
        #[qinvokable]
        #[cxx_name = "openShown"]
        fn open_shown(self: Pin<&mut Editor>);
        /// Takes over what stands in a field: `title`, `when`, `memory` and so on.
        #[qinvokable]
        fn write(self: Pin<&mut Editor>, field: &QString, words: &QString);
        /// Makes the time that stands in the instructions the time of the task.
        #[qinvokable]
        #[cxx_name = "takeOffer"]
        fn take_offer(self: Pin<&mut Editor>);
        /// Leaves the task out: only at this time, for today, or the next few times.
        #[qinvokable]
        #[cxx_name = "skipAt"]
        fn skip_at(self: &Editor, at: &QString);
        #[qinvokable]
        #[cxx_name = "skipToday"]
        fn skip_today(self: &Editor);
        #[qinvokable]
        fn skip(self: &Editor, times: i32);
        /// Takes that back.
        #[qinvokable]
        #[cxx_name = "undoSkip"]
        fn undo_skip(self: &Editor);
        /// Asks a model what somebody means with the time that stands there.
        #[qinvokable]
        #[cxx_name = "askWhen"]
        fn ask_when(self: Pin<&mut Editor>);
        /// Takes over a switch: `send`, `delete`, `film` or `enabled`.
        #[qinvokable]
        #[cxx_name = "switchTo"]
        fn switch_to(self: Pin<&mut Editor>, field: &QString, on: bool);
        /// Lets the task use an app, or no longer.
        #[qinvokable]
        fn allow(self: Pin<&mut Editor>, package: &QString, allowed: bool);
        /// Asks which apps there are.
        #[qinvokable]
        #[cxx_name = "lookUpApps"]
        fn look_up_apps(self: Pin<&mut Editor>);
        /// Saves it, and does it at once if `start`. `saved` follows, or `view.trouble` says why not.
        #[qinvokable]
        fn save(self: Pin<&mut Editor>, start: bool);
        /// Forgets how it is done.
        #[qinvokable]
        #[cxx_name = "forgetWay"]
        fn forget_way(self: &Editor);
        /// Deletes the task. `deleted` follows.
        #[qinvokable]
        fn remove(self: Pin<&mut Editor>);
    }

    impl cxx_qt::Initialize for Editor {}
    impl cxx_qt::Threading for Editor {}
}

/// Writing a task, and changing one.
pub struct EditorRust {
    view: QVariant,
    shown: Option<View>,
    draft: Draft,
    apps: Vec<AppCard>,
}

impl Default for EditorRust {
    fn default() -> Self {
        Self { view: QVariant::default(), shown: None, draft: Draft::new(""), apps: Vec::new() }
    }
}

shows_a_view!(qobject::Editor);

impl qobject::Editor {
    fn current(&self) -> View {
        view(&self.draft, &hub().known(), &self.apps)
    }

    fn change(mut self: Pin<&mut Self>, change: impl FnOnce(&mut Draft)) {
        change(&mut self.as_mut().rust_mut().draft);
        self.renew();
    }

    fn open(mut self: Pin<&mut Self>, task: &QString, words: &QString) {
        let known = hub().known().task(&task.to_string()).map(|card| card.task.clone());
        let new = known.is_none();
        let draft = known.map_or_else(|| Draft::new(&words.to_string()), Draft::of);
        self.as_mut().change(|old| *old = draft);
        if new {
            self.listen_for_a_time(true);
        }
    }

    /// Asks whether there is a time in what somebody has written, if nobody has said when.
    fn listen_for_a_time(self: Pin<&mut Self>, beginning: bool) {
        let text = self.draft.task.instructions.clone();
        if !self.draft.task.when.trim().is_empty() || text.trim().is_empty() {
            return;
        }
        let thread = self.qt_thread();
        hub().ask(Request::ReadWish { text: text.clone() }, move |_, answer| {
            let Ok(Reply::Wish(wish)) = answer else { return };
            let _ = thread.queue(move |editor| {
                // Somebody may have gone on writing meanwhile, and then the next answer is on its way.
                if editor.draft.task.instructions == text {
                    editor.change(|draft| draft.heard(wish, beginning));
                }
            });
        });
    }

    fn take_offer(self: Pin<&mut Self>) {
        self.change(Draft::take_wish);
    }

    fn skip_at(&self, at: &QString) {
        leave_out_at(&self.id(), at);
    }

    fn skip_today(&self) {
        leave_out(&self.id(), Skip::Today);
    }

    fn skip(&self, times: i32) {
        leave_out(&self.id(), Skip::Next(times.unsigned_abs().max(1)));
    }

    fn undo_skip(&self) {
        hub().send(Request::Unskip { task: self.id(), at: None });
    }

    fn open_shown(self: Pin<&mut Self>) {
        if let Some(shown) = hub().take_up() {
            self.change(|draft| *draft = Draft::shown(shown));
        }
    }

    fn write(mut self: Pin<&mut Self>, field: &QString, words: &QString) {
        let field = field.to_string();
        self.as_mut().change(|draft| draft.write(&field, &words.to_string()));
        if field == "instructions" {
            self.listen_for_a_time(false);
        }
    }

    fn ask_when(self: Pin<&mut Self>) {
        let (thread, when) = (self.qt_thread(), self.draft.task.when.clone());
        self.change(|draft| draft.guess = Guess::Asked(when.clone()));
        hub().ask(Request::InterpretSchedule { when: when.clone() }, move |_, answer| {
            let guess = match answer {
                Ok(Reply::Reading(reading)) => match reading.problem {
                    None => Guess::Means(reading.plain),
                    Some(why) => Guess::Unknown(why),
                },
                Ok(_) => Guess::None,
                Err(why) => Guess::Unknown(say(&why)),
            };
            let _ = thread.queue(move |editor| {
                // Somebody may have gone on writing meanwhile.
                if editor.draft.guess == Guess::Asked(when) {
                    editor.change(|draft| draft.guess = guess);
                }
            });
        });
    }

    fn switch_to(self: Pin<&mut Self>, field: &QString, on: bool) {
        self.change(|draft| draft.switch(&field.to_string(), on));
    }

    fn allow(self: Pin<&mut Self>, package: &QString, allowed: bool) {
        self.change(|draft| draft.allow(&package.to_string(), allowed));
    }

    fn look_up_apps(self: Pin<&mut Self>) {
        let phone = {
            let hub = hub();
            let known = hub.known();
            let first = known.phones.iter().flatten().next().map(|card| card.phone.id.clone());
            self.draft.task.phone.clone().or(first)
        };
        let (Some(phone), true) = (phone, self.apps.is_empty()) else { return };
        let thread = self.qt_thread();
        hub().ask(Request::Apps { phone }, move |_, answer| {
            let Ok(Reply::Apps(apps)) = answer else { return };
            let _ = thread.queue(move |mut editor| {
                editor.as_mut().rust_mut().apps = apps;
                editor.renew();
            });
        });
    }

    fn save(self: Pin<&mut Self>, start: bool) {
        let (task, thread) = (self.draft.finished(), self.qt_thread());
        self.change(|draft| {
            draft.trouble.clear();
            draft.saving = true;
        });
        hub().ask(Request::SaveTask(task), move |hub, answer: Answer| {
            if let Ok(reply @ Reply::Task(_)) = &answer {
                hub.learn(reply.clone());
            }
            match &answer {
                Ok(Reply::Task(card)) if start => hub.send(Request::RunNow { task: card.task.id.clone() }),
                Ok(Reply::Task(card)) => {
                    let words = after_saving(card, &hub.known());
                    hub.say(&words);
                }
                _ => {}
            }
            let _ = thread.queue(move |mut editor| match answer {
                Ok(Reply::Task(card)) => {
                    let id = QString::from(&card.task.id.0);
                    editor.as_mut().change(|draft| *draft = Draft::of(card.task));
                    editor.saved(id);
                }
                Ok(_) => {}
                Err(why) => editor.change(|draft| {
                    draft.saving = false;
                    draft.trouble = say(&why);
                }),
            });
        });
    }

    fn forget_way(&self) {
        hub().send(Request::ForgetRoute { task: self.id() });
    }

    fn remove(self: Pin<&mut Self>) {
        let thread = self.qt_thread();
        hub().ask(Request::DeleteTask { task: self.id() }, move |hub, answer| match answer {
            Ok(_) => drop(thread.queue(Self::deleted)),
            Err(why) => hub.complain(&say(&why)),
        });
    }

    fn id(&self) -> TaskId {
        self.draft.task.id.clone()
    }
}
