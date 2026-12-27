//! Where things are kept.

use std::env;
use std::path::{Path, PathBuf};

use crate::{StoreError, files};

/// The folders of one Tactotum.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folders {
    settings: PathBuf,
    data: PathBuf,
    state: PathBuf,
}

impl Folders {
    /// The usual ones: `~/.config/tactotum`, `~/.local/share/tactotum` and `~/.local/state/tactotum`, or wherever the
    /// system wants them. `TACTOTUM_HOME` puts everything into one folder.
    pub fn usual() -> Result<Self, StoreError> {
        Self::told_by(|name| env::var_os(name).map(PathBuf::from))
    }

    /// Everything in one folder, as with `TACTOTUM_HOME`.
    pub fn in_one(home: &Path) -> Self {
        Self { settings: home.to_owned(), data: home.join("data"), state: home.join("state") }
    }

    /// The usual ones, if these are the variables of the environment.
    pub fn told_by(variable: impl Fn(&str) -> Option<PathBuf>) -> Result<Self, StoreError> {
        if let Some(home) = variable("TACTOTUM_HOME").filter(|home| !home.as_os_str().is_empty()) {
            return Ok(Self::in_one(&std::path::absolute(&home).unwrap_or(home)));
        }
        let folder = |name: &str| variable(name).filter(|folder| folder.is_absolute());
        let or_home = |name: &str, usual: &str| {
            folder(name)
                .or_else(|| folder("HOME").map(|home| home.join(usual)))
                .map(|folder| folder.join("tactotum"))
                .ok_or(StoreError::NoHome)
        };
        Ok(Self {
            settings: or_home("XDG_CONFIG_HOME", ".config")?,
            data: or_home("XDG_DATA_HOME", ".local/share")?,
            state: or_home("XDG_STATE_HOME", ".local/state")?,
        })
    }

    /// Makes those that are missing.
    ///
    /// One that somebody has chosen with `TACTOTUM_HOME` and that was there before keeps its rights: others may use it
    /// too. What we put into it is private all the same.
    pub fn prepare(&self) -> Result<(), StoreError> {
        let chosen = self.data.starts_with(&self.settings) && self.settings.is_dir();
        if chosen {
            files::not_for_everybody(&self.settings)?;
        } else {
            files::private_folder(&self.settings)?;
        }
        for folder in [&self.tasks(), &self.data, &self.notebooks(), &self.state, &self.runs()] {
            files::private_folder(folder)?;
        }
        Ok(())
    }

    /// `settings.toml`
    pub fn settings_file(&self) -> PathBuf {
        self.settings.join("settings.toml")
    }

    /// One file for each task.
    pub fn tasks(&self) -> PathBuf {
        self.settings.join("tasks")
    }

    /// One file for each notebook.
    pub fn notebooks(&self) -> PathBuf {
        self.data.join("notebooks")
    }

    /// The database.
    pub fn database(&self) -> PathBuf {
        self.data.join("tactotum.sqlite")
    }

    /// One folder for each run, with its film and pictures.
    pub fn runs(&self) -> PathBuf {
        self.state.join("runs")
    }

    /// What does not have to survive: the log and the lock.
    pub fn state(&self) -> &Path {
        &self.state
    }

    /// The three of them, for whoever wants to delete everything.
    pub fn all(&self) -> [&Path; 3] {
        [&self.settings, &self.data, &self.state]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shared_folder_stays_shared_and_ours_in_it_are_private() {
        use std::fs::{self, Permissions};
        use std::os::unix::fs::PermissionsExt as _;
        let home = tempfile::tempdir().unwrap();
        let folders = Folders::in_one(home.path());
        let rights = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        fs::set_permissions(home.path(), Permissions::from_mode(0o755)).unwrap();
        folders.prepare().unwrap();
        folders.prepare().unwrap();
        assert_eq!(
            (rights(home.path()), rights(&folders.tasks()), rights(&folders.state)),
            (0o755, 0o700, 0o700)
        );
        // Where everybody may write, everybody could put something in our place.
        fs::set_permissions(home.path(), Permissions::from_mode(0o777)).unwrap();
        assert!(matches!(folders.prepare(), Err(StoreError::ForEverybody(_))));
        // One that is not there yet is ours.
        let new = home.path().join("new");
        Folders::in_one(&new).prepare().unwrap();
        assert_eq!(rights(&new), 0o700);
    }

    #[test]
    fn everything_is_where_the_system_wants_it() {
        let folders = Folders::told_by(|name| match name {
            "HOME" => Some("/home/ada".into()),
            "XDG_STATE_HOME" => Some("/var/ada".into()),
            _ => None,
        })
        .unwrap();
        assert_eq!(folders.tasks(), Path::new("/home/ada/.config/tactotum/tasks"));
        assert_eq!(folders.notebooks(), Path::new("/home/ada/.local/share/tactotum/notebooks"));
        assert_eq!(folders.runs(), Path::new("/var/ada/tactotum/runs"));
        assert!(matches!(Folders::told_by(|_| None), Err(StoreError::NoHome)));
    }
}
