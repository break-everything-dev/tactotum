//! The window of Tactotum: the day, the tasks, the phone, and what was done.
//!
//! It does no work itself. Everything comes from the service, over the socket that `tactotum-protocol`
//! describes. `docs/window.md` says how the parts belong together.

mod autostart;
// CXX-Qt writes the unsafe code between Rust and Qt for us; the bridges themselves have next to none. And what
// QML calls is a method of an object, whether it needs the object or not.
#[allow(
    unsafe_code,
    unused_qualifications,
    clippy::needless_pass_by_value,
    clippy::unnecessary_box_returns,
    clippy::unused_self
)]
mod bridge;
mod client;
mod hub;
pub mod model;
mod moving;
mod remembered;
mod single;
mod start;
#[cfg(feature = "testing")]
pub mod testing;

use std::env;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString, QUrl};

/// Opens the window and stays until it is closed for good. Returns the exit code.
pub fn run() -> i32 {
    if single::call_the_first() {
        return 0;
    }
    draw_with_the_processor();
    let mut app = QGuiApplication::new();
    let mut engine = QQmlApplicationEngine::new();
    let (Some(mut app), Some(mut engine)) = (app.as_mut(), engine.as_mut()) else { return 1 };
    app.as_mut().set_application_name(&QString::from("tactotum-window"));
    app.as_mut().set_application_display_name(&QString::from("Tactotum"));
    app.as_mut().set_application_version(&QString::from(env!("CARGO_PKG_VERSION")));
    bridge::application::prepare();
    use_our_module();
    engine.as_mut().load(&QUrl::from("qrc:/qt/qml/Tactotum/qml/Main.qml"));
    app.exec()
}

/// Has Qt draw with the processor instead of the graphics card, unless somebody wants it otherwise.
///
/// What we show stands still nearly all the time, and the program is there day and night: without the card it
/// starts faster and needs a third of the memory, and a laptop with two cards does not wake the large one.
///
/// To be called at the very start, while there is only one thread.
pub fn draw_with_the_processor() {
    const BACKEND: &str = "QT_QUICK_BACKEND";
    if env::var_os(BACKEND).is_none() {
        // SAFETY: only called before any other thread exists.
        #[allow(unsafe_code)]
        unsafe {
            env::set_var(BACKEND, "software");
        }
    }
}

/// Keeps the linker from leaving out what only QML refers to.
#[allow(unsafe_code)] // Both macros call a function that CXX-Qt has written, and that only registers things.
pub fn use_our_module() {
    cxx_qt::init_crate!(tactotum_window);
    cxx_qt::init_qml_module!("Tactotum");
}
