//! What the tests in QML need: Qt's test programme, and the pretend service as an object.

use core::pin::Pin;
use std::ffi::{CString, c_char};
use std::path::Path;

use cxx_qt::CxxQtType as _;
use cxx_qt_lib::QString;
use tactotum_protocol::News;

use crate::hub::hub;
use crate::testing::{Pretend, Scene, moment};

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;

        include!(<QtQuickTest/quicktest.h>);
        unsafe fn quick_test_main(
            count: i32,
            arguments: *mut *mut c_char,
            name: *const c_char,
            folder: *const c_char,
        ) -> i32;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type PretendService = super::PretendServiceRust;

        /// Starts it at a scene, see `Scene::named`, for somebody who has done the first steps or not.
        #[qinvokable]
        fn start(self: Pin<&mut PretendService>, scene: &QString, settled: bool);
        /// Ends it without a word, as a crash would.
        #[qinvokable]
        fn stop(self: Pin<&mut PretendService>);
        /// Everything that was asked for since the start, one JSON object in each line.
        #[qinvokable]
        fn requests(self: &PretendService) -> QString;
        /// Whether everything that the window has asked has been answered.
        #[qinvokable]
        #[cxx_name = "isQuiet"]
        fn is_quiet(self: &PretendService) -> bool;
        /// Tells everybody something, in the words of the protocol: the JSON of a `News`.
        #[qinvokable]
        fn tell(self: &PretendService, news: &QString);
        /// Stops the clock of the window at the moment at which everything happens.
        #[qinvokable]
        #[cxx_name = "stopTheClock"]
        fn stop_the_clock(self: &PretendService);
        /// Nobody has chosen a model yet.
        #[qinvokable]
        #[cxx_name = "forgetModels"]
        fn forget_models(self: &PretendService);
        /// Light or dark, and how large the letters are in percent.
        #[qinvokable]
        fn dress(self: &PretendService, dark: bool, letters: i32);
        /// The folder for pictures, if somebody wants any, and which ones.
        #[qinvokable]
        fn pictures(self: &PretendService) -> QString;
        #[qinvokable]
        #[cxx_name = "picturesOf"]
        fn pictures_of(self: &PretendService) -> QString;
    }
}

/// The pretend service as an object.
#[derive(Default)]
pub struct PretendServiceRust {
    service: Option<Pretend>,
}

impl qobject::PretendService {
    fn start(mut self: Pin<&mut Self>, scene: &QString, settled: bool) {
        self.as_mut().stop();
        // Every test begins as if nothing had ever been set up.
        let home = tactotum_protocol::home();
        let _ = std::fs::remove_dir_all(&home);
        let mut remembered = crate::remembered::Remembered::load(&home);
        remembered.settled_in = settled;
        remembered.told_about_closing = settled;
        if let Err(why) = remembered.save() {
            complain(&format!("Nothing can be written down: {why}"));
        }
        match Pretend::open(Scene::named(&scene.to_string()), false) {
            Ok(service) => self.rust_mut().service = Some(service),
            Err(why) => complain(&format!("The pretend service could not start: {why}")),
        }
    }

    fn stop(self: Pin<&mut Self>) {
        if let Some(service) = self.rust_mut().service.take() {
            service.close();
        }
    }

    fn requests(&self) -> QString {
        self.service.as_ref().map_or_else(QString::default, |service| QString::from(&service.requests()))
    }

    fn is_quiet(&self) -> bool {
        hub().is_quiet()
    }

    fn tell(&self, news: &QString) {
        match (&self.service, serde_json::from_str::<News>(&news.to_string())) {
            (Some(service), Ok(news)) => service.tell(news),
            (_, Err(why)) => complain(&format!("These are no news: {why}")),
            _ => complain("There is no service that could tell anything"),
        }
    }

    fn stop_the_clock(&self) {
        hub().freeze(Some(moment()));
    }

    fn forget_models(&self) {
        hub().change_settings(|settings| {
            settings.models.clear();
            settings.usual_models.clear();
        });
    }

    fn dress(&self, dark: bool, letters: i32) {
        use tactotum_core::settings::Theme;
        hub().change_settings(|settings| settings.theme = if dark { Theme::Dark } else { Theme::Light });
        hub().remember(|window| window.letters = letters.unsigned_abs());
    }

    fn pictures(&self) -> QString {
        QString::from(&std::env::var("TACTOTUM_PICTURES").unwrap_or_default())
    }

    fn pictures_of(&self) -> QString {
        QString::from(&std::env::var("TACTOTUM_PICTURES_OF").unwrap_or_default())
    }
}

/// Runs the tests in a folder, as `qmltestrunner` would, and returns the exit code. The arguments are Qt's:
/// after the name of the program for instance the name of a test, to run only that.
pub fn run_qml_tests(folder: &Path, arguments: impl Iterator<Item = String>) -> i32 {
    crate::draw_with_the_processor();
    crate::use_our_module();
    let words = arguments.filter_map(|word| CString::new(word).ok());
    let mut arguments: Vec<*mut c_char> = words.map(CString::into_raw).collect();
    let count = i32::try_from(arguments.len()).unwrap_or_default();
    arguments.push(std::ptr::null_mut());
    let folder = CString::new(folder.to_string_lossy().into_owned()).unwrap_or_default();
    // SAFETY: the arguments are what a `main` in C gets, ending with a null pointer, and like those they
    // stay for as long as the program runs. The name and the folder outlive the call.
    unsafe {
        qobject::quick_test_main(count, arguments.as_mut_ptr(), c"tactotum-window".as_ptr(), folder.as_ptr())
    }
}

#[allow(clippy::print_stderr)]
fn complain(what: &str) {
    eprintln!("{what}");
}
