//! What surrounds the pages, and the only object that opens the connection to the service.

use core::pin::Pin;

use cxx_qt::casting::Upcast as _;
use cxx_qt::{CxxQtType as _, Threading as _};
use cxx_qt_lib::{QString, QVariant};
use tactotum_core::run::RunId;
use tactotum_protocol::Request;

use super::renews;
use crate::client::Client;
use crate::hub::{self, Happening, hub};
use crate::model::shell::{View, pause_end, view};
use crate::remembered::Remembered;
use crate::single::wait_for_others;
use crate::start::start_service;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("tactotum-window/application.h");
        #[rust_name = "give_memory_back"]
        fn giveMemoryBack(object: &QObject);
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QVariant, view, READ, NOTIFY)]
        #[qproperty(bool, settled, READ, NOTIFY)]
        type Shell = super::ShellRust;

        /// Somebody has started the program a second time and wants to see the window.
        #[qsignal]
        #[cxx_name = "comeForward"]
        fn come_forward(self: Pin<&mut Shell>);

        /// Something is worth saying that belongs to no page.
        #[qsignal]
        fn notice(self: Pin<&mut Shell>, words: QString, trouble: bool);

        /// The service has ended, and the window may do the same.
        #[qsignal]
        fn finished(self: Pin<&mut Shell>);

        /// Lets time pass on the pages, and says after how many milliseconds to do so again.
        #[qinvokable]
        fn tick(self: &Shell) -> i32;

        /// Looks for the service again, after it has gone away.
        #[qinvokable]
        #[cxx_name = "connectAgain"]
        fn connect_again(self: &Shell);

        /// Lets things start by themselves again.
        #[qinvokable]
        #[cxx_name = "goOn"]
        fn go_on(self: &Shell);

        /// Lets nothing start by itself for so many days, or until somebody says so if it is none.
        #[qinvokable]
        fn pause(self: &Shell, days: i32);

        /// Stops what is running.
        #[qinvokable]
        fn stop(self: &Shell, run: &QString);

        /// The window is gone, and for the time being there is only the icon next to the clock.
        #[qinvokable]
        fn rest(self: &Shell);

        /// Ends the service; `finished` follows.
        #[qinvokable]
        fn quit(self: Pin<&mut Shell>);

        /// The first steps have been taken or left out, or somebody wants to take them again.
        #[qinvokable]
        #[cxx_name = "settleIn"]
        fn settle_in(self: Pin<&mut Shell>, done: bool);

        /// Whether the owner knows that closing the window does not end the service.
        #[qinvokable]
        #[cxx_name = "knowsAboutClosing"]
        fn knows_about_closing(self: &Shell) -> bool;

        /// Now they do.
        #[qinvokable]
        #[cxx_name = "toldAboutClosing"]
        fn told_about_closing(self: &Shell);
    }

    impl cxx_qt::Initialize for Shell {}
    impl cxx_qt::Threading for Shell {}
}

/// What surrounds the pages.
#[derive(Default)]
pub struct ShellRust {
    view: QVariant,
    /// Whether the first steps have been taken, or left out.
    settled: bool,
    shown: Option<View>,
}

impl cxx_qt::Initialize for qobject::Shell {
    fn initialize(mut self: Pin<&mut Self>) {
        let thread = self.qt_thread();
        let tell = move |event| {
            // If the window is gone, nobody needs to know any more.
            let _ = thread.queue(|_| hub().handle(event));
        };
        let client = Client::new(tactotum_protocol::address(), start_service, tell);
        let hub = hub::open(client, Remembered::load(&tactotum_protocol::home()));

        let thread = self.qt_thread();
        hub.listen(move |happening| match happening {
            Happening::Changed => thread.queue(Self::renew).is_ok(),
            Happening::Notice { words, trouble } => {
                let (words, trouble) = (words.clone(), *trouble);
                thread.queue(move |shell| shell.notice(QString::from(&words), trouble)).is_ok()
            }
            Happening::News(_) | Happening::Connected => !thread.is_destroyed(),
        });
        let thread = self.qt_thread();
        // Without this a second window opens, which is a nuisance and no more.
        let _ = wait_for_others(move || drop(thread.queue(Self::come_forward)));

        self.as_mut().rust_mut().settled = hub.remembered().settled_in;
        self.renew();
        hub.connect();
    }
}

renews!(qobject::Shell);

impl qobject::Shell {
    fn current(&self) -> View {
        view(&hub().known())
    }

    fn tick(&self) -> i32 {
        hub().tick()
    }

    fn connect_again(&self) {
        hub().connect_again();
    }

    fn go_on(&self) {
        hub().send(Request::Pause { paused: false, until: None });
    }

    fn pause(&self, days: i32) {
        let until = (days > 0).then(|| pause_end(&hub().known().now, days.unsigned_abs()));
        hub().send(Request::Pause { paused: true, until });
    }

    fn stop(&self, run: &QString) {
        hub().send(Request::Stop { run: RunId(run.to_string()) });
    }

    fn rest(&self) {
        // Qt deletes the window when it comes to it, and this comes after that.
        let _ = self.qt_thread().queue(|shell| qobject::give_memory_back((*shell).upcast()));
    }

    fn quit(self: Pin<&mut Self>) {
        let thread = self.qt_thread();
        hub().quit(move |_| drop(thread.queue(Self::finished)));
    }

    fn settle_in(mut self: Pin<&mut Self>, done: bool) {
        hub().remember(|window| window.settled_in = done);
        self.as_mut().rust_mut().settled = done;
        self.settled_changed();
    }

    fn knows_about_closing(&self) -> bool {
        hub().remembered().told_about_closing
    }

    fn told_about_closing(&self) {
        hub().remember(|window| window.told_about_closing = true);
    }
}
