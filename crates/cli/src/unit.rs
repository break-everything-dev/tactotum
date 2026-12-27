//! The service as a unit of systemd, so that it is there after logging in.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::client::Trouble;

const NAME: &str = "tactotum.service";
/// The same file that packages install, with another path.
const UNIT: &str = include_str!("../../../packaging/tactotum.service");
const USUAL_PLACE: &str = "/usr/bin/tactotum";

/// Where the unit of this user is.
pub fn file() -> Option<PathBuf> {
    let folder = |name: &str| std::env::var_os(name).map(PathBuf::from).filter(|folder| folder.is_absolute());
    let config = folder("XDG_CONFIG_HOME").or_else(|| folder("HOME").map(|home| home.join(".config")))?;
    Some(config.join("systemd/user").join(NAME))
}

/// Whether systemd looks after the service. A Tactotum with a home of its own is none of its business.
pub fn is_installed() -> bool {
    std::env::var_os("TACTOTUM_HOME").is_none() && systemctl(&["is-enabled", "--quiet", NAME])
}

/// Starts the unit. Returns whether systemd has done it.
pub async fn start() -> bool {
    let done = tokio::process::Command::new("systemctl")
        .args(["--user", "start", NAME])
        .stderr(Stdio::null())
        .status();
    done.await.is_ok_and(|status| status.success())
}

/// Writes the unit for this program and starts it.
pub fn install() -> Result<PathBuf, Trouble> {
    let file = file().ok_or_else(|| Trouble::new("There is no home folder.", None))?;
    let program = std::env::current_exe()?;
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(&file, unit_for(&program)?)?;
    if !systemctl(&["daemon-reload"]) || !systemctl(&["enable", "--now", NAME]) {
        return Err(Trouble::new(
            format!("The unit was written to {}, but systemd did not start it.", file.display()),
            "“systemctl --user status tactotum” says why.",
        ));
    }
    Ok(file)
}

/// Stops the unit and removes it. Returns whether there was one.
pub fn uninstall() -> Result<bool, Trouble> {
    let Some(file) = file().filter(|file| file.exists()) else { return Ok(false) };
    systemctl(&["disable", "--now", NAME]);
    std::fs::remove_file(&file)?;
    systemctl(&["daemon-reload"]);
    Ok(true)
}

/// Starts it anew. Returns whether systemd has done it.
pub fn restart() -> bool {
    systemctl(&["restart", NAME])
}

fn systemctl(arguments: &[&str]) -> bool {
    let mut command = Command::new("systemctl");
    command.arg("--user").args(arguments).stdout(Stdio::null()).stderr(Stdio::null());
    command.status().is_ok_and(|status| status.success())
}

fn unit_for(program: &Path) -> Result<String, Trouble> {
    let strange =
        || Trouble::new("systemd cannot start a program at this place.", "Move it to a simpler path.");
    let program = program.to_str().ok_or_else(strange)?;
    if program.chars().any(|letter| letter.is_control() || matches!(letter, '"' | '\\')) {
        return Err(strange());
    }
    // systemd replaces what follows a percent sign, and a dollar sign in arguments.
    let quoted = format!("\"{}\"", program.replace('%', "%%"));
    Ok(UNIT.replace(USUAL_PLACE, &quoted))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_unit_starts_this_program_wherever_it_is() {
        let unit = unit_for(Path::new("/home/ada/my 100% tools/tactotum")).unwrap();
        assert!(unit.contains("\nExecStart=\"/home/ada/my 100%% tools/tactotum\" service\n"), "{unit}");
        assert!(!unit.contains(USUAL_PLACE));
        assert!(unit_for(Path::new("/tmp/a\nb/tactotum")).is_err());
    }
}
