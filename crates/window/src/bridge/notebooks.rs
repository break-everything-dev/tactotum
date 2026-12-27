//! The notebooks.

use core::pin::Pin;

use cxx_qt::{CxxQtType as _, Threading as _};
use cxx_qt_lib::{QString, QVariant};
use tactotum_core::memory::Notebook;
use tactotum_protocol::{News, Reply, Request};

use super::renews;
use crate::hub::{Happening, hub};
use crate::model::notebooks::{Asked, View, open, view};
use crate::model::shell::say;

/// So many entries of a journal are shown.
const ENTRIES: u32 = 100;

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
        type Notebooks = super::NotebooksRust;

        /// Opens a notebook.
        #[qinvokable]
        fn open(self: Pin<&mut Notebooks>, name: &QString);
        /// Looks at an earlier version, counted from the newest.
        #[qinvokable]
        #[cxx_name = "lookAt"]
        fn look_at(self: Pin<&mut Notebooks>, version: i32);
        /// Makes that version the present one again.
        #[qinvokable]
        #[cxx_name = "bringBack"]
        fn bring_back(self: &Notebooks);
        /// Writes the page by hand.
        #[qinvokable]
        fn write(self: &Notebooks, text: &QString);
        /// Searches the journal.
        #[qinvokable]
        fn search(self: Pin<&mut Notebooks>, words: &QString);
        /// Deletes the notebook and its journal.
        #[qinvokable]
        fn remove(self: Pin<&mut Notebooks>);
    }

    impl cxx_qt::Initialize for Notebooks {}
    impl cxx_qt::Threading for Notebooks {}
}

/// The notebooks.
#[derive(Default)]
pub struct NotebooksRust {
    view: QVariant,
    shown: Option<View>,
    asked: Asked,
}

impl cxx_qt::Initialize for qobject::Notebooks {
    fn initialize(self: Pin<&mut Self>) {
        let thread = self.qt_thread();
        hub().listen(move |happening| match happening {
            Happening::Changed => thread.queue(Self::renew).is_ok(),
            Happening::Connected | Happening::News(News::Notebooks) => thread.queue(Self::ask).is_ok(),
            _ => !thread.is_destroyed(),
        });
        self.ask();
    }
}

renews!(qobject::Notebooks);

impl qobject::Notebooks {
    fn current(&self) -> View {
        view(&hub().known(), &self.asked)
    }

    fn name(&self) -> String {
        open(&hub().known(), &self.asked.chosen).map(|card| card.notebook.name.clone()).unwrap_or_default()
    }

    /// Asks for what belongs to the open notebook.
    fn ask(self: Pin<&mut Self>) {
        let name = self.name();
        let thread = self.qt_thread();
        let of = name.clone();
        self.ask_journal();
        if name.is_empty() {
            return;
        }
        hub().ask(Request::Versions { name }, move |hub, answer| {
            let versions = match answer {
                Ok(Reply::Versions(versions)) => versions,
                Ok(_) => return,
                Err(why) => return hub.complain(&say(&why)),
            };
            let _ = thread.queue(move |notebooks| {
                if notebooks.name() == of {
                    notebooks.change(|asked| asked.versions = versions);
                }
            });
        });
    }

    fn ask_journal(self: Pin<&mut Self>) {
        let (name, search, thread) = (self.name(), self.asked.search.clone(), self.qt_thread());
        self.renew();
        if name.is_empty() {
            return;
        }
        let (of, words) = (name.clone(), search.clone());
        hub().ask(Request::Journal { name, search, limit: ENTRIES }, move |_, answer| {
            let Ok(Reply::Journal(journal)) = answer else { return };
            let _ = thread.queue(move |notebooks| {
                // Somebody may have gone on writing meanwhile.
                if notebooks.name() == of && notebooks.asked.search == words {
                    notebooks.change(|asked| asked.journal = journal);
                }
            });
        });
    }

    fn change(mut self: Pin<&mut Self>, change: impl FnOnce(&mut Asked)) {
        change(&mut self.as_mut().rust_mut().asked);
        self.renew();
    }

    fn open(mut self: Pin<&mut Self>, name: &QString) {
        self.as_mut().rust_mut().asked = Asked { chosen: name.to_string(), ..Asked::default() };
        self.ask();
    }

    fn look_at(self: Pin<&mut Self>, version: i32) {
        self.change(|asked| asked.version = version.unsigned_abs() as usize);
    }

    fn bring_back(&self) {
        if let Some(version) = self.asked.versions.get(self.asked.version) {
            self.save(version.text.clone());
        }
    }

    fn write(&self, text: &QString) {
        self.save(text.to_string());
    }

    fn save(&self, text: String) {
        hub().send(Request::WriteNotebook(Notebook { name: self.name(), text }));
    }

    fn search(mut self: Pin<&mut Self>, words: &QString) {
        self.as_mut().rust_mut().asked.search = words.to_string();
        self.ask_journal();
    }

    fn remove(self: Pin<&mut Self>) {
        hub().send(Request::DeleteNotebook { name: self.name() });
        self.change(|asked| *asked = Asked::default());
    }
}
