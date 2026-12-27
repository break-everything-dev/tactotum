//! What is on disk, opened.

use tactotum_protocol::Failure;
use tactotum_store::{Database, Films, Folders, Notebooks, SettingsFile, StoreError, TaskFolder};

/// Everything on disk.
#[derive(Debug)]
pub struct Store {
    /// Where all of it is.
    pub folders: Folders,
    /// The task files.
    pub tasks: TaskFolder,
    /// The notebooks.
    pub notebooks: Notebooks,
    /// The settings.
    pub settings: SettingsFile,
    /// Films and pictures.
    pub films: Films,
    /// Everything else.
    pub database: Database,
}

impl Store {
    /// Opens it, and makes what is missing.
    pub fn open(folders: &Folders) -> Result<Self, StoreError> {
        folders.prepare()?;
        Ok(Self {
            tasks: TaskFolder::new(folders.tasks()),
            notebooks: Notebooks::new(folders.notebooks()),
            settings: SettingsFile::new(folders.settings_file()),
            films: Films::new(folders.runs()),
            database: Database::open(&folders.database())?,
            folders: folders.clone(),
        })
    }
}

/// What went wrong, for people.
pub fn failure(what: impl Into<String>, hint: impl Into<Option<&'static str>>) -> Failure {
    Failure { what: sentence(&what.into()), hint: hint.into().map(str::to_owned) }
}

/// Errors begin with a small letter and have no full stop, because they may stand in the middle of a sentence. Here
/// they stand alone.
pub fn sentence(text: &str) -> String {
    let mut letters = text.trim().chars();
    let Some(first) = letters.next() else { return String::new() };
    let mut sentence: String = first.to_uppercase().chain(letters).collect();
    if !sentence.ends_with(['.', '!', '?', '…']) {
        sentence.push('.');
    }
    sentence
}

/// For `map_err`.
#[expect(clippy::needless_pass_by_value, reason = "it is handed to map_err")]
pub fn told(error: StoreError) -> Failure {
    let hint = match &error {
        StoreError::NoHome => Some("Set HOME, or TACTOTUM_HOME to a folder of your own."),
        StoreError::Mistake { .. } => {
            Some("Open it in an editor and mend it. Nothing in it has been changed.")
        }
        StoreError::TooNew => Some("Install the newer version again."),
        _ => None,
    };
    failure(error.to_string(), hint)
}

/// For `map_err`.
#[expect(clippy::needless_pass_by_value, reason = "it is handed to map_err")]
pub fn phone_trouble(trouble: tactotum_device::Trouble) -> Failure {
    failure(trouble.to_string(), trouble.hint())
}

/// For `map_err`.
#[expect(clippy::needless_pass_by_value, reason = "it is handed to map_err")]
pub fn mind_trouble(error: tactotum_core::ports::ModelError) -> Failure {
    failure(error.to_string(), crate::real::hint(&error))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_become_sentences() {
        assert_eq!(sentence("the phone is not connected"), "The phone is not connected.");
        assert_eq!(sentence("Is it there?"), "Is it there?");
        assert_eq!(sentence(""), "");
    }
}
