//! A run, looked at afterwards or while it goes on.

use core::pin::Pin;

use cxx_qt::{CxxQtType as _, Threading as _};
use cxx_qt_lib::{QString, QVariant};
use tactotum_core::run::RunId;
use tactotum_protocol::{News, Request, just_once};

use super::renews;
use crate::hub::{Happening, hub};
use crate::model::run::{Asked, View, asked, view};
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
        type RunLog = super::RunLogRust;

        /// It has been thrown away.
        #[qsignal]
        fn deleted(self: Pin<&mut RunLog>);

        /// Shows this run.
        #[qinvokable]
        fn open(self: Pin<&mut RunLog>, run: &QString);
        /// Keeps it when its time has come, or no longer.
        #[qinvokable]
        fn keep(self: Pin<&mut RunLog>, keep: bool);
        /// Throws it away now. `deleted` follows.
        #[qinvokable]
        fn remove(self: Pin<&mut RunLog>);
        /// Does the same task once more.
        #[qinvokable]
        fn again(self: &RunLog);
    }

    impl cxx_qt::Initialize for RunLog {}
    impl cxx_qt::Threading for RunLog {}
}

/// A run, looked at afterwards or while it goes on.
#[derive(Default)]
pub struct RunLogRust {
    view: QVariant,
    shown: Option<View>,
    id: RunId,
    asked: Asked,
}

impl cxx_qt::Initialize for qobject::RunLog {
    fn initialize(self: Pin<&mut Self>) {
        let thread = self.qt_thread();
        hub().listen(move |happening| match happening {
            Happening::Changed => thread.queue(Self::renew).is_ok(),
            Happening::Connected => thread.queue(Self::ask).is_ok(),
            // Only now there is a film, and a day on which it will be thrown away.
            Happening::News(News::Ended(run)) => {
                let id = run.id.clone();
                thread
                    .queue(move |log| {
                        if log.id == id {
                            log.ask();
                        }
                    })
                    .is_ok()
            }
            _ => !thread.is_destroyed(),
        });
        self.renew();
    }
}

renews!(qobject::RunLog);

impl qobject::RunLog {
    fn current(&self) -> View {
        view(&self.asked, &hub().known())
    }

    fn open(mut self: Pin<&mut Self>, run: &QString) {
        self.as_mut().rust_mut().id = RunId(run.to_string());
        self.ask();
    }

    fn ask(self: Pin<&mut Self>) {
        if self.id == RunId::default() {
            return;
        }
        let (thread, id) = (self.qt_thread(), self.id.clone());
        hub().ask(Request::Run { run: id.clone() }, move |_, answer| {
            let _ = thread.queue(move |mut log| {
                if log.id == id {
                    log.as_mut().rust_mut().asked = asked(answer);
                    log.renew();
                    acknowledge(&id);
                }
            });
        });
    }

    fn keep(self: Pin<&mut Self>, keep: bool) {
        let thread = self.qt_thread();
        hub().ask(Request::Keep { run: self.id.clone(), keep }, move |hub, answer| match answer {
            Ok(_) => drop(thread.queue(Self::ask)),
            Err(why) => hub.complain(&say(&why)),
        });
    }

    fn remove(self: Pin<&mut Self>) {
        let (thread, id) = (self.qt_thread(), self.id.clone());
        hub().ask(Request::DeleteRun { run: id.clone() }, move |hub, answer| match answer {
            Ok(_) => {
                hub.forget_run(&id);
                let _ = thread.queue(Self::deleted);
            }
            Err(why) => hub.complain(&say(&why)),
        });
    }

    fn again(&self) {
        let Some(Ok(card)) = &self.asked else { return };
        hub().send(match &card.run.task {
            Some(task) => Request::RunNow { task: task.clone() },
            None => Request::Do { task: just_once(&card.run.instructions, None) },
        });
    }
}

/// Whoever looks at a run that went wrong has seen it.
fn acknowledge(run: &RunId) {
    if hub().known().attention.iter().any(|missed| missed.id == *run) {
        hub().send(Request::Seen { run: Some(run.clone()) });
    }
}
