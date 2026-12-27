//! Runs `tests/qml`: the real window without a screen, against the pretend service.
//!
//! `cargo test -p tactotum-window --test window -- Today` runs what is about the day.

use std::path::Path;
use std::process::ExitCode;
use std::{env, fs};

fn main() -> ExitCode {
    let home = env::temp_dir().join(format!("tactotum-window-tests-{}", std::process::id()));
    // SAFETY: there is only this thread so far.
    #[allow(unsafe_code)]
    unsafe {
        env::set_var("TACTOTUM_HOME", &home);
    }
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/qml");
    let code = tactotum_window::testing::run_qml_tests(&folder, env::args());
    let _ = fs::remove_dir_all(home);
    ExitCode::from(u8::try_from(code).unwrap_or(1))
}
