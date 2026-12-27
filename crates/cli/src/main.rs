//! The program `tactotum`: everything that the service can do, in plain words.

mod arguments;
mod client;
mod commands;
mod mcp;
mod program;
mod show;
mod unit;

use std::process::ExitCode;

use arguments::{Arguments, Command, Service};
use clap::{CommandFactory as _, Parser as _};
use client::Trouble;
use commands::Done;
use tactotum_service::Options;

/// What a program ends with if the service is not there.
const NOT_RUNNING: u8 = 3;
/// And if everything went as it should, but a run did not do what was wanted.
const NOT_DONE: u8 = 4;

fn main() -> ExitCode {
    let Arguments { json, command } = Arguments::parse();
    let done = match command {
        Command::Service { command: None | Some(Service::Run), pretend } => {
            tactotum_service::run(Options { pretend }).map_err(|error| Trouble::new(error.to_string(), None))
        }
        Command::Completions { shell } => {
            clap_complete::generate(shell, &mut Arguments::command(), "tactotum", &mut std::io::stdout());
            Ok(())
        }
        Command::Manual { folder } => {
            clap_mangen::generate_to(Arguments::command(), folder).map_err(Trouble::from)
        }
        command => ask(command, json),
    };
    let Err(trouble) = done else { return ExitCode::SUCCESS };
    match &trouble {
        Trouble::NotDone => {}
        trouble if json => show::json(&serde_json::json!({ "error": trouble.to_string() })),
        Trouble::Failed(failure) => {
            show::aside(&failure.what);
            if let Some(hint) = &failure.hint {
                show::aside(hint);
            }
        }
        Trouble::NotRunning => show::aside(trouble.to_string()),
    }
    ExitCode::from(match trouble {
        Trouble::Failed(_) => 1,
        // 2 is what a command that makes no sense ends with.
        Trouble::NotRunning => NOT_RUNNING,
        Trouble::NotDone => NOT_DONE,
    })
}

fn ask(command: Command, json: bool) -> Done {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
    let done = runtime.block_on(commands::run(command, json));
    // Something may still wait for a key that nobody will press.
    runtime.shutdown_background();
    done
}
