//! What the owner has decided for all tasks.

use core::pin::Pin;

use cxx_qt::{CxxQtType as _, Threading as _};
use cxx_qt_lib::{QString, QVariant};
use serde::Serialize;
use tactotum_core::settings::Settings;
use tactotum_protocol::{Finding, Health, News, Reply, Request, Secret};

use super::renews;
use crate::hub::{Happening, hub};
use crate::model::settings::{self, Asked, View as Shared, view};
use crate::model::shell::say;
use crate::model::time::moment;
use crate::model::{bounds, decoder, models};
use crate::remembered::LETTERS;
use crate::{autostart, moving};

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
        #[qproperty(QString, trouble, READ, NOTIFY)]
        type Preferences = super::PreferencesRust;

        /// Gives a job to a model: `decide`, `see`, `think` or `search`.
        #[qinvokable]
        fn give(self: &Preferences, job: &QString, model: &QString);
        /// Asks the model something small.
        #[qinvokable]
        #[cxx_name = "tryModel"]
        fn try_model(self: Pin<&mut Preferences>, model: &QString);
        /// Asks all services again which models they have.
        #[qinvokable]
        #[cxx_name = "findModels"]
        fn find_models(self: Pin<&mut Preferences>);
        /// Asks which apps there are on the phone.
        #[qinvokable]
        #[cxx_name = "findApps"]
        fn find_apps(self: Pin<&mut Preferences>);

        /// Looks at another set of models.
        #[qinvokable]
        #[cxx_name = "openSet"]
        fn open_set(self: Pin<&mut Preferences>, name: &QString);
        /// Makes a new one.
        #[qinvokable]
        #[cxx_name = "addSet"]
        fn add_set(self: Pin<&mut Preferences>, name: &QString);
        /// Removes one.
        #[qinvokable]
        #[cxx_name = "removeSet"]
        fn remove_set(self: Pin<&mut Preferences>, name: &QString);
        /// Uses one for all tasks that do not name another.
        #[qinvokable]
        #[cxx_name = "useSet"]
        fn use_set(self: &Preferences, name: &QString);

        /// Adds a service. Says whether that was possible; if not, `trouble` says why.
        #[qinvokable]
        #[cxx_name = "addService"]
        fn add_service(
            self: Pin<&mut Preferences>,
            name: &QString,
            kind: &QString,
            address: &QString,
            key: &QString,
        ) -> bool;
        /// Removes a service and its key.
        #[qinvokable]
        #[cxx_name = "removeService"]
        fn remove_service(self: &Preferences, name: &QString);
        /// Puts the key of a service into the keyring, or takes it out if there is none.
        #[qinvokable]
        #[cxx_name = "setKey"]
        fn set_key(self: Pin<&mut Preferences>, service: &QString, key: &QString);

        /// Changes a number.
        #[qinvokable]
        #[cxx_name = "setNumber"]
        fn set_number(self: &Preferences, key: &QString, number: i32);
        /// Changes a switch.
        #[qinvokable]
        #[cxx_name = "switchTo"]
        fn switch_to(self: &Preferences, key: &QString, on: bool);
        /// Light, dark, or as the desktop has it.
        #[qinvokable]
        #[cxx_name = "setTheme"]
        fn set_theme(self: &Preferences, theme: &QString);
        /// Out of bounds or not: `add`, `remove`, `harmless` or `suspect`.
        #[qinvokable]
        fn bound(self: Pin<&mut Preferences>, package: &QString, act: &QString);

        /// Looks whether everything that is needed is there.
        #[qinvokable]
        fn examine(self: Pin<&mut Preferences>);

        /// How large the letters are, in percent.
        #[qinvokable]
        #[cxx_name = "setLetters"]
        fn set_letters(self: &Preferences, percent: i32);
        /// Nothing glides.
        #[qinvokable]
        #[cxx_name = "setLessMotion"]
        fn set_less_motion(self: &Preferences, less: bool);
        /// Starts together with the desktop, or not.
        #[qinvokable]
        #[cxx_name = "setAutostart"]
        fn set_autostart(self: Pin<&mut Preferences>, on: bool);
    }

    impl cxx_qt::Initialize for Preferences {}
    impl cxx_qt::Threading for Preferences {}
}

/// What the owner has decided.
#[derive(Default)]
pub struct PreferencesRust {
    view: QVariant,
    trouble: QString,
    shown: Option<View>,
    asked: Asked,
    decoder: String,
}

/// What the page shows: what belongs to the service, and what only the window knows.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct View {
    #[serde(flatten)]
    shared: Shared,
    letters: u32,
    sizes: Vec<u32>,
    less_motion: bool,
    autostart: bool,
    /// Tasks are done after a restart as well, because of that or because systemd sees to it.
    starts: bool,
    /// How to see films, if this computer cannot show them yet.
    decoder: String,
    version: &'static str,
    service: String,
}

impl cxx_qt::Initialize for qobject::Preferences {
    fn initialize(mut self: Pin<&mut Self>) {
        let thread = self.qt_thread();
        hub().listen(move |happening| match happening {
            Happening::Changed => thread.queue(Self::renew).is_ok(),
            Happening::Connected => thread.queue(Self::ask).is_ok(),
            // A service or a key may have come.
            Happening::News(News::Settings) => thread.queue(Self::find_models).is_ok(),
            Happening::News(News::Phones(_)) => thread.queue(Self::find_apps).is_ok(),
            _ => !thread.is_destroyed(),
        });
        self.as_mut().rust_mut().asked.memory = memory();
        if !moving::available() {
            let release = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
            self.as_mut().rust_mut().decoder = decoder::how_to_get(&release);
        }
        self.ask();
    }
}

renews!(qobject::Preferences);

impl qobject::Preferences {
    fn current(&self) -> View {
        let hub = hub();
        let (known, window) = (hub.known(), hub.remembered());
        View {
            shared: view(&known, &self.asked),
            letters: window.letters,
            sizes: LETTERS.to_vec(),
            less_motion: window.less_motion,
            autostart: autostart::is_on(),
            starts: autostart::starts_by_itself(),
            decoder: self.decoder.clone(),
            version: env!("CARGO_PKG_VERSION"),
            service: known.program.clone(),
        }
    }

    fn look(mut self: Pin<&mut Self>, change: impl FnOnce(&mut Asked)) {
        change(&mut self.as_mut().rust_mut().asked);
        self.renew();
    }

    fn change(&self, change: impl FnOnce(&mut Settings)) {
        hub().change_settings(change);
    }

    fn complain(mut self: Pin<&mut Self>, why: &str) {
        self.as_mut().rust_mut().trouble = QString::from(why);
        self.trouble_changed();
    }

    fn ask(mut self: Pin<&mut Self>) {
        self.as_mut().find_models();
        self.find_apps();
    }

    // ---- models ----

    fn find_models(self: Pin<&mut Self>) {
        let services: Vec<String> = hub().known().settings().services.into_keys().collect();
        let known = services.clone();
        let thread = self.qt_thread();
        self.look(|asked| asked.models.retain(|name, _| known.contains(name)));
        for service in services {
            let (thread, name) = (thread.clone(), service.clone());
            hub().ask(Request::Models { service }, move |_, answer| {
                let models = match answer {
                    Ok(Reply::Models(models)) => Ok(models),
                    Ok(_) => return,
                    Err(why) => Err(say(&why)),
                };
                let _ = thread.queue(move |this| this.look(|asked| drop(asked.models.insert(name, models))));
            });
        }
    }

    fn give(&self, job: &QString, model: &QString) {
        let set = self.asked.set.clone();
        self.change(|all| models::give(all, &set, &job.to_string(), &model.to_string()));
    }

    fn try_model(self: Pin<&mut Self>, model: &QString) {
        let key = model.to_string();
        let Some(choice) = models::choice_of(&key) else { return };
        let thread = self.qt_thread();
        self.look(|asked| asked.trying.clone_from(&key));
        hub().ask(Request::TryModel(choice), move |_, answer| {
            let said = match answer {
                Ok(Reply::Tried { millis, sees }) => {
                    let sees = if sees { "and it can see pictures" } else { "but it cannot see pictures" };
                    Some((format!("It works: answered in {}, {sees}.", moment(millis)), true))
                }
                Ok(_) => None,
                Err(why) => Some((say(&why), false)),
            };
            let _ = thread.queue(move |this| {
                this.look(|asked| {
                    asked.trying.clear();
                    if let Some(said) = said {
                        asked.tried.insert(key, said);
                    }
                });
            });
        });
    }

    fn open_set(self: Pin<&mut Self>, name: &QString) {
        self.look(|asked| asked.set = name.to_string());
    }

    fn add_set(self: Pin<&mut Self>, name: &QString) {
        let (like, mut added) = (self.asked.set.clone(), None);
        self.change(|all| added = models::add_set(all, &like, &name.to_string()));
        if let Some(added) = added {
            self.look(|asked| asked.set = added);
        }
    }

    fn remove_set(self: Pin<&mut Self>, name: &QString) {
        self.change(|all| models::remove_set(all, &name.to_string()));
        self.look(|asked| asked.set.clear());
    }

    fn use_set(&self, name: &QString) {
        self.change(|all| all.usual_models = name.to_string());
    }

    fn add_service(
        mut self: Pin<&mut Self>,
        name: &QString,
        kind: &QString,
        address: &QString,
        key: &QString,
    ) -> bool {
        let mut added = Ok(());
        self.change(|all| {
            added = models::add_service(all, &name.to_string(), &kind.to_string(), &address.to_string());
        });
        self.as_mut().complain(added.err().unwrap_or_default());
        if added.is_ok() && !key.is_empty() {
            self.set_key(&QString::from(name.to_string().trim()), key);
        }
        added.is_ok()
    }

    fn remove_service(&self, name: &QString) {
        let name = name.to_string();
        hub().send(Request::ForgetKey { service: name.clone() });
        self.change(|all| drop(all.services.remove(&name)));
    }

    fn set_key(self: Pin<&mut Self>, service: &QString, key: &QString) {
        let (service, key) = (service.to_string(), key.to_string().trim().to_owned());
        hub().send(if key.is_empty() {
            Request::ForgetKey { service }
        } else {
            Request::SetKey { service, key: Secret(key) }
        });
    }

    // ---- apps ----

    fn find_apps(self: Pin<&mut Self>) {
        let thread = self.qt_thread();
        let phone = hub().known().phones.iter().flatten().next().map(|card| card.phone.id.clone());
        self.renew();
        let Some(phone) = phone else { return };
        hub().ask(Request::Apps { phone }, move |_, answer| {
            let Ok(Reply::Apps(apps)) = answer else { return };
            let _ = thread.queue(move |this| this.look(|asked| asked.apps = apps));
        });
    }

    fn bound(self: Pin<&mut Self>, package: &QString, act: &QString) {
        self.change(|all| bounds::bound(all, &package.to_string(), &act.to_string()));
        // Only the service knows whether an app is still suspected.
        self.find_apps();
    }

    fn examine(self: Pin<&mut Self>) {
        let thread = self.qt_thread();
        self.look(|asked| (asked.examining, asked.findings) = (true, Vec::new()));
        hub().ask(Request::Examine, move |_, answer| {
            let findings = match answer {
                Ok(Reply::Findings(mut findings)) => {
                    // The service cannot know, since it is running.
                    if !autostart::starts_by_itself() {
                        findings.push(settings::sleeps_after_a_restart());
                    }
                    findings
                }
                Ok(_) => Vec::new(),
                Err(why) => vec![Finding { what: why.what, health: Health::Bad, advice: why.hint }],
            };
            let _ = thread.queue(move |this| {
                this.look(|asked| (asked.examining, asked.findings) = (false, findings));
            });
        });
    }

    // ---- the simple ones ----

    fn set_number(&self, key: &QString, number: i32) {
        self.change(|all| settings::set_number(all, &key.to_string(), number.unsigned_abs()));
    }

    fn switch_to(&self, key: &QString, on: bool) {
        self.change(|all| settings::set_switch(all, &key.to_string(), on));
    }

    fn set_theme(&self, theme: &QString) {
        self.change(|all| settings::set_theme(all, &theme.to_string()));
    }

    fn set_letters(&self, percent: i32) {
        hub().remember(|window| {
            window.letters = percent.unsigned_abs().clamp(LETTERS[0], LETTERS[LETTERS.len() - 1]);
        });
    }

    fn set_less_motion(&self, less: bool) {
        hub().remember(|window| window.less_motion = less);
    }

    fn set_autostart(self: Pin<&mut Self>, on: bool) {
        if let Err(why) = autostart::set(on) {
            hub().complain(&format!("The desktop could not be told: {why}."));
        }
        self.renew();
    }
}

/// How much memory this computer has, in bytes.
fn memory() -> Option<u64> {
    let all = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = all.lines().find_map(|line| line.strip_prefix("MemTotal:"))?;
    let kilobytes: u64 = line.trim().strip_suffix("kB")?.trim().parse().ok()?;
    Some(kilobytes * 1024)
}
