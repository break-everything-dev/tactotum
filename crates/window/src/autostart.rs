//! Starting together with the desktop: a file in the folder that every Linux desktop looks into.

use std::path::{Path, PathBuf};
use std::{env, fs, io};

/// Whether Tactotum starts together with the desktop.
pub fn is_on() -> bool {
    file().is_some_and(|file| file.exists())
}

/// Whether tasks are done after a restart without anybody opening the window: because of us, or because systemd starts
/// the service, which is what the installation offers.
pub fn starts_by_itself() -> bool {
    let wanted =
        settings().map(|settings| settings.join("systemd/user/default.target.wants/tactotum.service"));
    is_on()
        || env::var_os("TACTOTUM_HOME").is_none()
            && wanted.is_some_and(|unit| unit.symlink_metadata().is_ok())
}

/// Has it do so, or no longer.
pub fn set(on: bool) -> io::Result<()> {
    let file = file().ok_or_else(|| io::Error::other("there is no home folder"))?;
    if !on {
        return match fs::remove_file(file) {
            Err(why) if why.kind() != io::ErrorKind::NotFound => Err(why),
            _ => Ok(()),
        };
    }
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(file, entry(&env::current_exe()?))
}

/// Where the entry lies. A Tactotum with a home of its own, for tests, does not touch the real desktop.
fn file() -> Option<PathBuf> {
    if env::var_os("TACTOTUM_HOME").is_some() {
        return Some(tactotum_protocol::home().join("autostart.desktop"));
    }
    Some(settings()?.join("autostart/tactotum.desktop"))
}

/// Where the programs of this user keep their settings.
fn settings() -> Option<PathBuf> {
    let folder = |name| env::var_os(name).map(PathBuf::from).filter(|folder: &PathBuf| folder.is_absolute());
    folder("XDG_CONFIG_HOME").or_else(|| folder("HOME").map(|home| home.join(".config")))
}

fn entry(program: &Path) -> String {
    // The four signs that the standard for these files wants to have marked inside quotes.
    let program =
        program.to_string_lossy().replace('\\', "\\\\\\\\").replace('"', "\\\\\"").replace('`', "\\\\`");
    let program = program.replace('$', "\\\\$").replace('%', "%%");
    format!(
        "[Desktop Entry]\nType=Application\nName=Tactotum\nComment=Does things on your phone while you are away\n\
         Exec=\"{program}\" --hidden\nIcon=tactotum\nTerminal=false\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_entry_starts_this_program_without_a_window() {
        let entry = entry(Path::new("/opt/my tools/tactotum-window"));
        assert!(entry.contains("Exec=\"/opt/my tools/tactotum-window\" --hidden\n"), "{entry}");
        assert!(super::entry(Path::new("/a/50% off")).contains("50%% off"));
    }
}
