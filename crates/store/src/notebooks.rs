//! Notebooks: one page of Markdown each, for the model and for people.

use std::fs;
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use tactotum_core::memory::Notebook;

use crate::{StoreError, files};

const ENDING: &str = ".md";

/// The folder with the notebooks.
#[derive(Debug, Clone)]
pub struct Notebooks {
    path: PathBuf,
}

impl Notebooks {
    /// The notebooks in this folder.
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// The folder.
    pub fn path(&self) -> &Path {
        &self.path
    }

    fn file(&self, name: &str) -> Result<PathBuf, StoreError> {
        if files::is_name(name) {
            Ok(self.path.join(format!("{name}{ENDING}")))
        } else {
            Err(StoreError::BadName(tactotum_core::text::plain(name, 60)))
        }
    }

    /// The names of all notebooks.
    pub fn names(&self) -> Result<Vec<String>, StoreError> {
        files::names(&self.path, ENDING)
    }

    /// A notebook and when it was last written. One that is not there yet is empty.
    pub fn read(&self, name: &str) -> Result<(Notebook, Option<Timestamp>), StoreError> {
        let file = self.file(name)?;
        let text = files::read(&file)?.unwrap_or_default();
        let changed = fs::metadata(&file).and_then(|about| about.modified()).ok();
        let changed = changed.and_then(|time| Timestamp::try_from(time).ok());
        Ok((Notebook { name: name.to_owned(), text }, changed))
    }

    /// Replaces the page.
    pub fn write(&self, notebook: &Notebook) -> Result<(), StoreError> {
        let file = self.file(&notebook.name)?;
        files::private_folder(&self.path)?;
        files::write(&file, notebook.text.as_bytes())
    }

    /// Deletes a notebook.
    pub fn delete(&self, name: &str) -> Result<(), StoreError> {
        files::remove(&self.file(name)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_notebook_begins_empty_and_keeps_what_is_written() {
        let home = tempfile::tempdir().unwrap();
        let notebooks = Notebooks::new(home.path().join("notebooks"));
        assert_eq!(
            notebooks.read("plan").unwrap(),
            (Notebook { name: "plan".into(), text: String::new() }, None)
        );
        let page = Notebook { name: "plan".into(), text: "# Plan\n\nLevel 12.\n".into() };
        notebooks.write(&page).unwrap();
        assert_eq!(notebooks.read("plan").unwrap().0, page);
        assert_eq!(notebooks.names().unwrap(), ["plan"]);
        notebooks.delete("plan").unwrap();
        assert_eq!(notebooks.names().unwrap(), Vec::<String>::new());
        assert!(notebooks.read("../plan").is_err());
    }
}
