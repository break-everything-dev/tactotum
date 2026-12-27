//! Showing how something is done, so that a task can be made of it.

use core::pin::Pin;

use cxx_qt::{CxxQtType as _, Threading as _};
use cxx_qt_lib::QVariant;
use serde::Serialize;
use tactotum_core::phone::{PhoneId, Reach};
use tactotum_protocol::{News, Reply, Request};

use super::renews;
use crate::hub::{Happening, hub};
use crate::model::day::StepRow;
use crate::model::shell::say;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QVariant, view, READ, NOTIFY)]
        type Showing = super::ShowingRust;

        /// A task has been made of it, to be looked over in the editor.
        #[qsignal]
        fn drafted(self: Pin<&mut Showing>);

        /// Begins to watch.
        #[qinvokable]
        fn begin(self: Pin<&mut Showing>);
        /// That was all. `drafted` follows.
        #[qinvokable]
        fn finish(self: Pin<&mut Showing>);
        /// Forgets it.
        #[qinvokable]
        fn cancel(self: Pin<&mut Showing>);
    }

    impl cxx_qt::Initialize for Showing {}
    impl cxx_qt::Threading for Showing {}
}

/// Showing how something is done.
#[derive(Default)]
pub struct ShowingRust {
    view: QVariant,
    shown: Option<View>,
    steps: Vec<String>,
    /// A task is being made of what was shown.
    writing: bool,
    trouble: String,
}

/// What the page shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct View {
    /// The phone that can be used for it. Empty: there is none.
    phone: String,
    name: String,
    /// It is watching.
    watching: bool,
    writing: bool,
    steps: Vec<StepRow>,
    trouble: String,
}

impl cxx_qt::Initialize for qobject::Showing {
    fn initialize(self: Pin<&mut Self>) {
        let thread = self.qt_thread();
        hub().listen(move |happening| match happening {
            Happening::Changed => thread.queue(Self::renew).is_ok(),
            Happening::News(News::Saw { what, .. }) => {
                let what = what.clone();
                thread.queue(move |showing| showing.saw(what)).is_ok()
            }
            _ => !thread.is_destroyed(),
        });
        self.renew();
    }
}

renews!(qobject::Showing);

impl qobject::Showing {
    fn current(&self) -> View {
        let hub = hub();
        let known = hub.known();
        let ready = known.phones.iter().flatten().filter(|card| card.phone.reach == Reach::Ready);
        let card = ready.clone().find(|card| card.showing).or_else(|| ready.clone().next());
        let last = self.steps.len();
        View {
            phone: card.map(|card| card.phone.id.0.clone()).unwrap_or_default(),
            name: card.map(|card| card.phone.name.clone()).unwrap_or_default(),
            watching: card.is_some_and(|card| card.showing),
            writing: self.writing,
            steps: self
                .steps
                .iter()
                .enumerate()
                .map(|(place, what)| StepRow {
                    key: place.to_string(),
                    what: what.clone(),
                    busy: false,
                    above: place > 0,
                    below: place + 1 < last,
                })
                .collect(),
            trouble: self.trouble.clone(),
        }
    }

    fn saw(mut self: Pin<&mut Self>, what: String) {
        self.as_mut().rust_mut().steps.push(what);
        self.renew();
    }

    fn phone(&self) -> PhoneId {
        PhoneId(self.current().phone)
    }

    fn begin(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().steps.clear();
        self.ask(|phone| Request::StartShowing { phone });
    }

    fn cancel(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().steps.clear();
        self.ask(|phone| Request::CancelShowing { phone });
    }

    fn finish(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().writing = true;
        self.ask(|phone| Request::StopShowing { phone });
    }

    fn ask(mut self: Pin<&mut Self>, request: impl FnOnce(PhoneId) -> Request) {
        let (thread, request) = (self.qt_thread(), request(self.phone()));
        self.as_mut().rust_mut().trouble.clear();
        self.renew();
        hub().ask(request, move |hub, answer| {
            let drafted = matches!(answer, Ok(Reply::Shown(_)));
            let trouble = match answer {
                Ok(Reply::Shown(shown)) => {
                    hub.lay_down(shown);
                    String::new()
                }
                Ok(_) => String::new(),
                Err(why) => say(&why),
            };
            let _ = thread.queue(move |mut showing| {
                let mut fields = showing.as_mut().rust_mut();
                fields.writing = false;
                fields.trouble = trouble;
                showing.as_mut().renew();
                if drafted {
                    showing.drafted();
                }
            });
        });
    }
}
