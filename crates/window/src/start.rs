//! Starting the service, whose program lies next to the window or in the `PATH`.

use std::env;
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use tactotum_protocol::Failure;

/// Why the service cannot be started, and what to do.
pub type CannotStart = Failure;

const SERVICE: &str = "tactotum";

/// Starts `tactotum service` and leaves it to itself: it goes on when the window ends.
pub fn start_service() -> Result<(), CannotStart> {
    let program = find().ok_or_else(|| Failure {
        what: "Tactotum's service is missing: there is no program “tactotum” beside this one or in the PATH."
            .into(),
        hint: Some("Install Tactotum again, or start “tactotum service” yourself.".into()),
    })?;
    let mut command = Command::new(program);
    command.arg("service").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    // A group of its own, so that Ctrl+C in a terminal that started the window does not end it.
    command.process_group(0);
    command.spawn().map(drop).map_err(|why| Failure {
        what: format!("Tactotum's service could not be started: {why}."),
        hint: None,
    })
}

fn find() -> Option<PathBuf> {
    let beside = env::current_exe().ok().and_then(|own| own.parent().map(Path::to_owned));
    let path = env::var_os("PATH").unwrap_or_default();
    beside
        .into_iter()
        .chain(env::split_paths(&path))
        .map(|folder| folder.join(SERVICE))
        .find(|program| program.is_file())
}
