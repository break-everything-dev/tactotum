//! Films and pictures: one folder for each run.

use std::fs;
use std::path::{Path, PathBuf};

use tactotum_core::run::RunId;

use crate::{StoreError, files};

/// The folder with the folders.
#[derive(Debug, Clone)]
pub struct Films {
    path: PathBuf,
}

/// The folder of one run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunFolder {
    path: PathBuf,
}

impl Films {
    /// The films in this folder.
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// The folder of a run. It is not made before something is put into it.
    pub fn of(&self, run: &RunId) -> Result<RunFolder, StoreError> {
        if files::is_name(&run.0) {
            Ok(RunFolder { path: self.path.join(&run.0) })
        } else {
            Err(StoreError::BadName(tactotum_core::text::plain(&run.0, 60)))
        }
    }

    /// Throws away the film and the pictures of a run.
    pub fn delete(&self, run: &RunId) -> Result<(), StoreError> {
        let folder = self.of(run)?.path;
        match fs::remove_dir_all(&folder) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(StoreError::at(&folder)(error)),
            _ => Ok(()),
        }
    }

    /// Runs that have a folder, in order. After a crash there may be some that nobody knows.
    pub fn runs(&self) -> Vec<RunId> {
        let entries = fs::read_dir(&self.path).into_iter().flatten().flatten();
        let mut names: Vec<RunId> =
            entries.filter_map(|entry| entry.file_name().into_string().ok()).map(RunId).collect();
        names.sort_unstable();
        names
    }

    /// How much all of them take, in bytes.
    pub fn bytes(&self) -> u64 {
        size(&self.path)
    }

    /// How much more would fit on the disk, in bytes.
    pub fn room(&self) -> Option<u64> {
        let about = rustix::fs::statvfs(&self.path).ok()?;
        Some(about.f_bavail.saturating_mul(about.f_frsize))
    }
}

impl RunFolder {
    /// Makes the folder.
    pub fn prepare(&self) -> Result<(), StoreError> {
        files::private_folder(&self.path)
    }

    /// Where the film is, or will be.
    pub fn film(&self) -> PathBuf {
        self.path.join("film.mp4")
    }

    /// Where the picture from before a step is.
    pub fn picture(&self, step: u32) -> PathBuf {
        self.path.join(format!("step-{step:03}.jpg"))
    }

    /// Keeps the picture from before a step.
    pub fn put_picture(&self, step: u32, jpeg: &[u8]) -> Result<(), StoreError> {
        self.prepare()?;
        files::write(&self.picture(step), jpeg)
    }
}

fn size(path: &Path) -> u64 {
    let entries = fs::read_dir(path).into_iter().flatten().flatten();
    entries
        .map(|entry| match entry.metadata() {
            Ok(about) if about.is_dir() => size(&entry.path()),
            Ok(about) => about.len(),
            Err(_) => 0,
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_takes_its_pictures_along() {
        let home = tempfile::tempdir().unwrap();
        let films = Films::new(home.path().join("runs"));
        let run = RunId("20261227-193000-000".into());
        assert_eq!((films.bytes(), films.runs()), (0, vec![]));
        films.of(&run).unwrap().put_picture(3, b"12345").unwrap();
        assert_eq!((films.bytes(), films.runs()), (5, vec![run.clone()]));
        assert!(films.room().unwrap() > 0);
        films.delete(&run).unwrap();
        films.delete(&run).unwrap();
        assert_eq!(films.runs(), []);
        assert!(films.delete(&RunId("..".into())).is_err());
    }
}
