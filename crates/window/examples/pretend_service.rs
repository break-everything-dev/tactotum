//! A service with a made-up phone and invented tasks, to work on the window without a phone.
//!
//! ```bash
//! export TACTOTUM_HOME=/tmp/pretend            # a home of its own, to be thrown away
//! cargo run -p tactotum-window --example pretend_service -- question &
//! cargo run -p tactotum-window
//! ```
//!
//! The scenes are `busy`, `quiet`, `question`, `many`, `fresh`, `trouble`, `asleep` and `morning`.
#![allow(clippy::print_stdout, clippy::print_stderr)]

use std::process::ExitCode;
use std::time::Duration;
use std::{env, thread};

use tactotum_core::run::RunId;
use tactotum_window::testing::{Pretend, Scene};

fn main() -> ExitCode {
    let scene = Scene::named(&env::args().nth(1).unwrap_or_default());
    let service = match Pretend::open(scene, true) {
        Ok(service) => service,
        Err(why) => {
            eprintln!("The pretend service could not start: {why}");
            return ExitCode::FAILURE;
        }
    };
    println!("Pretending at {}. Ctrl+C ends it.", tactotum_protocol::address().display());
    if scene == Scene::Busy {
        service.go_on(&RunId("0900".into()));
    }
    while !service.is_closed() {
        thread::sleep(Duration::from_millis(200));
    }
    ExitCode::SUCCESS
}
