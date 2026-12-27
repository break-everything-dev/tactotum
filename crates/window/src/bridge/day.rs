//! The day.

use core::pin::Pin;

use cxx_qt::CxxQtType as _;
use cxx_qt_lib::{QString, QVariant};
use tactotum_core::{run::RunId, task::TaskId};
use tactotum_protocol::{Request, Skip, just_once};

use super::shows_a_view;
use crate::hub::hub;
use crate::model::day::{View, view};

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
        /// Leaves a task out until midnight.
        #[qinvokable]
        #[cxx_name = "skipToday"]
        fn skip_today(self: &Day, task: &QString);
        /// Takes back what was said with `later` and `skip`.
        #[qinvokable]
        fn undo(self: &Day, task: &QString);
        /// Stops a run.
        #[qinvokable]
        fn stop(self: &Day, run: &QString);
        /// Shows what has gone well earlier, or no longer.
        #[qinvokable]
        fn unfold(self: Pin<&mut Day>);
    }

    impl cxx_qt::Initialize for Day {}
    impl cxx_qt::Threading for Day {}
}

/// The day.
#[derive(Default)]
pub struct DayRust {
    view: QVariant,
    shown: Option<View>,
    unfolded: bool,
}

shows_a_view!(qobject::Day);

impl qobject::Day {
    fn current(&self) -> View {
        view(&hub().known(), self.unfolded)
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
        let how = Skip::Next(u32::try_from(times).unwrap_or(1).max(1));
        hub().send(Request::Skip { task: id(task), how });
    }

    fn skip_today(&self, task: &QString) {
        hub().send(Request::Skip { task: id(task), how: Skip::Today });
    }

    fn undo(&self, task: &QString) {
        hub().send(Request::Unskip { task: id(task), at: None });
    }

    fn stop(&self, run: &QString) {
        hub().send(Request::Stop { run: RunId(run.to_string()) });
    }

    fn unfold(mut self: Pin<&mut Self>) {
        let unfolded = !self.unfolded;
        self.as_mut().rust_mut().unfolded = unfolded;
        self.renew();
    }
}

fn id(task: &QString) -> TaskId {
    TaskId(task.to_string())
}
