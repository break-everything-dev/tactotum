//! The day.

use core::pin::Pin;

use cxx_qt::{CxxQtType as _, Threading as _};
use cxx_qt_lib::{QString, QVariant};
use tactotum_core::{run::RunId, task::TaskId};
use tactotum_protocol::{Reply, Request, Skip, Wish, just_once};

use super::shows_a_view;
use crate::hub::hub;
use crate::model::day::{Unfolded, View, view};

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
        type Day = super::DayRust;

        /// Does something now, and never again by itself.
        #[qinvokable]
        fn once(self: &Day, words: &QString);
        /// Looks whether there is a time in the words that somebody is writing: `view.wish`.
        #[qinvokable]
        fn listen(self: Pin<&mut Day>, words: &QString);
        /// Answers a question of a run.
        #[qinvokable]
        fn answer(self: &Day, run: &QString, yes: bool);
        /// Does a task now instead of at its time.
        #[qinvokable]
        fn start(self: &Day, task: &QString);
        /// Puts a task off.
        #[qinvokable]
        fn later(self: &Day, task: &QString);
        /// Leaves a task out, so many times.
        #[qinvokable]
        fn skip(self: &Day, task: &QString, times: i32);
        /// Leaves a task out exactly at this time.
        #[qinvokable]
        #[cxx_name = "skipAt"]
        fn skip_at(self: &Day, task: &QString, at: &QString);
        /// Leaves a task out until midnight.
        #[qinvokable]
        #[cxx_name = "skipToday"]
        fn skip_today(self: &Day, task: &QString);
        /// Takes back what was said with `later` and `skip`, for this time.
        #[qinvokable]
        fn undo(self: &Day, task: &QString, at: &QString);
        /// Somebody has seen that a run went wrong. Without a run: all of them.
        #[qinvokable]
        fn seen(self: &Day, run: &QString);
        /// Shows what has gone well earlier today, or no longer.
        #[qinvokable]
        fn unfold(self: Pin<&mut Day>);
        /// Shows all that went wrong.
        #[qinvokable]
        #[cxx_name = "unfoldMissed"]
        fn unfold_missed(self: Pin<&mut Day>);
        /// Shows so many of the days before.
        #[qinvokable]
        #[cxx_name = "lookBack"]
        fn look_back(self: Pin<&mut Day>, days: i32);
    }

    impl cxx_qt::Initialize for Day {}
    impl cxx_qt::Threading for Day {}
}

/// The day.
#[derive(Default)]
pub struct DayRust {
    view: QVariant,
    shown: Option<View>,
    unfolded: Unfolded,
    /// What somebody is writing, and the time in it.
    words: String,
    wish: Option<Wish>,
}

shows_a_view!(qobject::Day);

impl qobject::Day {
    fn current(&self) -> View {
        view(&hub().known(), self.unfolded, self.wish.as_ref())
    }

    fn listen(mut self: Pin<&mut Self>, words: &QString) {
        let words = words.to_string();
        self.as_mut().rust_mut().words.clone_from(&words);
        let thread = self.qt_thread();
        hub().ask(Request::ReadWish { text: words.clone() }, move |_, answer| {
            let Ok(Reply::Wish(wish)) = answer else { return };
            let _ = thread.queue(move |mut day| {
                // Somebody may have gone on writing meanwhile.
                if day.words == words {
                    day.as_mut().rust_mut().wish = Some(wish).filter(|wish| !wish.when.is_empty());
                    day.renew();
                }
            });
        });
    }

    fn once(&self, words: &QString) {
        hub().send(Request::Do { task: just_once(words.to_string().trim(), None) });
    }

    fn answer(&self, run: &QString, yes: bool) {
        hub().send(Request::Answer { run: RunId(run.to_string()), yes });
    }

    fn start(&self, task: &QString) {
        hub().send(Request::RunNow { task: id(task) });
    }

    fn later(&self, task: &QString) {
        hub().send(Request::Later { task: id(task), minutes: None });
    }

    fn skip(&self, task: &QString, times: i32) {
        leave_out(&id(task), Skip::Next(times.unsigned_abs().max(1)));
    }

    fn skip_at(&self, task: &QString, at: &QString) {
        leave_out_at(&id(task), at);
    }

    fn skip_today(&self, task: &QString) {
        leave_out(&id(task), Skip::Today);
    }

    fn undo(&self, task: &QString, at: &QString) {
        hub().send(Request::Unskip { task: id(task), at: at.to_string().parse().ok() });
    }

    fn seen(&self, run: &QString) {
        let run = Some(run.to_string()).filter(|run| !run.is_empty()).map(RunId);
        hub().send(Request::Seen { run });
    }

    fn change(mut self: Pin<&mut Self>, change: impl FnOnce(&mut Unfolded)) {
        change(&mut self.as_mut().rust_mut().unfolded);
        self.renew();
    }

    fn unfold(self: Pin<&mut Self>) {
        self.change(|unfolded| unfolded.today = !unfolded.today);
    }

    fn unfold_missed(self: Pin<&mut Self>) {
        self.change(|unfolded| unfolded.missed = true);
    }

    fn look_back(self: Pin<&mut Self>, days: i32) {
        self.change(|unfolded| unfolded.days = days.unsigned_abs());
    }
}

/// Leaves a task out.
pub(super) fn leave_out(task: &TaskId, how: Skip) {
    hub().send(Request::Skip { task: task.clone(), how });
}

/// Leaves a task out exactly at this time, as a row of the day or the page of the task has it.
pub(super) fn leave_out_at(task: &TaskId, at: &QString) {
    if let Ok(at) = at.to_string().parse() {
        leave_out(task, Skip::At(at));
    }
}

fn id(task: &QString) -> TaskId {
    TaskId(task.to_string())
}
