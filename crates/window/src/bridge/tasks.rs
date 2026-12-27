//! The directory of tasks.

use core::pin::Pin;

use cxx_qt::CxxQtType as _;
use cxx_qt_lib::{QString, QVariant};
use tactotum_core::task::TaskId;
use tactotum_protocol::Request;

use super::shows_a_view;
use crate::hub::hub;
use crate::model::tasks::{Order, View, view};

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
        type Tasks = super::TasksRust;

        /// Shows only what contains these words.
        #[qinvokable]
        fn search(self: Pin<&mut Tasks>, words: &QString);
        /// Puts them into another order: `next`, `title` or `latest`.
        #[qinvokable]
        fn sort(self: Pin<&mut Tasks>, order: &QString);
        /// Switches a task on or off.
        #[qinvokable]
        #[cxx_name = "switchTo"]
        fn switch_to(self: &Tasks, task: &QString, on: bool);
        /// Does a task now.
        #[qinvokable]
        fn start(self: &Tasks, task: &QString);
    }

    impl cxx_qt::Initialize for Tasks {}
    impl cxx_qt::Threading for Tasks {}
}

/// The directory of tasks.
#[derive(Default)]
pub struct TasksRust {
    view: QVariant,
    shown: Option<View>,
    words: String,
    order: Order,
}

shows_a_view!(qobject::Tasks);

impl qobject::Tasks {
    fn current(&self) -> View {
        view(&hub().known(), &self.words, self.order)
    }

    fn search(mut self: Pin<&mut Self>, words: &QString) {
        self.as_mut().rust_mut().words = words.to_string();
        self.renew();
    }

    fn sort(mut self: Pin<&mut Self>, order: &QString) {
        self.as_mut().rust_mut().order = Order::named(&order.to_string());
        self.renew();
    }

    fn switch_to(&self, task: &QString, on: bool) {
        let changed = hub().known().task(&task.to_string()).map(|card| card.task.clone());
        if let Some(mut task) = changed {
            task.enabled = on;
            hub().send(Request::SaveTask(task));
        }
    }

    fn start(&self, task: &QString) {
        hub().send(Request::RunNow { task: TaskId(task.to_string()) });
    }
}
