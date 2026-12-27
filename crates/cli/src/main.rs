//! The program `tactotum`.

use std::io::{self, Write as _};
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};
use tactotum_service::Options;

/// Does things on your Android phone while you are away.
#[derive(Debug, Parser)]
#[command(name = "tactotum", version, arg_required_else_help = true, disable_help_subcommand = true)]
struct Arguments {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Run the service itself. The window and the other commands start it when they need it.
    Service(Service),
}

#[derive(Debug, Args)]
struct Service {
    /// Use a made-up phone and a made-up model.
    #[arg(long, hide = true)]
    pretend: bool,
}

fn main() -> ExitCode {
    let Command::Service(Service { pretend }) = Arguments::parse().command;
    match tactotum_service::run(Options { pretend }) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let _ = writeln!(io::stderr(), "{error}");
            ExitCode::FAILURE
        }
    }
}
