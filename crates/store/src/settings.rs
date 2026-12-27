//! `settings.toml`, which people may edit. What we change in it leaves their comments alone.

use std::path::{Path, PathBuf};

use tactotum_core::settings::Settings;
use toml_edit::{DocumentMut, Item, Table, TableLike};

use crate::{StoreError, files};

const NAME: &str = "settings.toml";

/// The file with the settings.
#[derive(Debug, Clone)]
pub struct SettingsFile {
    path: PathBuf,
}

impl SettingsFile {
    /// This file.
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// Where it is.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Reads the settings. Without a file, everything is as usual.
    pub fn load(&self) -> Result<Settings, StoreError> {
        let text = files::read(&self.path)?.unwrap_or_default();
        toml_edit::de::from_str(&text).map_err(|error| mistake(&error.to_string()))
    }

    /// Writes the settings. Only what has changed is touched, and what is as usual is not written at all.
    pub fn save(&self, settings: &Settings) -> Result<(), StoreError> {
        let old = files::read(&self.path)?.unwrap_or_default();
        let before = self.load()?;
        if before == *settings {
            return Ok(());
        }
        let mut document: DocumentMut =
            old.parse().map_err(|error: toml_edit::TomlError| mistake(&error.to_string()))?;
        let as_document = |settings: &Settings| {
            toml_edit::ser::to_document(settings).map_err(|error| mistake(&error.to_string()))
        };
        change(document.as_table_mut(), as_document(&before)?.as_table(), as_document(settings)?.as_table());
        files::write(&self.path, document.to_string().as_bytes())
    }
}

fn mistake(what: &str) -> StoreError {
    // The parser draws an arrow below the line; the first and the last line say it all.
    let lines: Vec<&str> = what.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    let what = match lines.as_slice() {
        [first, .., last] => format!("{first}: {last}"),
        lines => lines.join(" "),
    };
    StoreError::Mistake { file: NAME.to_owned(), what: tactotum_core::text::plain(&what, 300) }
}

/// Changes in `file` whatever is different between `before` and `after`.
fn change(file: &mut dyn TableLike, before: &dyn TableLike, after: &dyn TableLike) {
    for (name, _) in before.iter().filter(|(name, _)| !after.contains_key(name)) {
        file.remove(name);
    }
    for (name, new) in after.iter() {
        let old = before.get(name);
        if old.is_some_and(|old| old.to_string() == new.to_string()) {
            continue;
        }
        if let Some(new) = new.as_table_like() {
            let nothing = Table::new();
            let mut old = old.and_then(Item::as_table_like).unwrap_or(&nothing);
            if file.get(name).and_then(Item::as_table_like).is_none() {
                let mut table = Table::new();
                table.set_implicit(true);
                file.insert(name, Item::Table(table));
                // What was usual so far counts no longer once the table is there, so all of it has to be said.
                old = &nothing;
            }
            if let Some(table) = file.get_mut(name).and_then(Item::as_table_like_mut) {
                change(table, old, new);
            }
        } else if let Some(there) = file.get_mut(name).and_then(Item::as_value_mut)
            && let Some(new) = new.as_value()
        {
            // The comment behind a value stays there.
            let decor = there.decor().clone();
            *there = new.clone();
            *there.decor_mut() = decor;
        } else {
            file.insert(name, new.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tactotum_core::settings::{ModelChoice, ModelService, ModelSet, Provider, Theme};

    use super::*;

    fn file(text: &str) -> (tempfile::TempDir, SettingsFile) {
        let home = tempfile::tempdir().unwrap();
        let file = SettingsFile::new(home.path().join(NAME));
        fs::write(file.path(), text).unwrap();
        (home, file)
    }

    fn with_models() -> Settings {
        let mut settings = Settings { keep_days: 7, usual_models: "small".into(), ..Settings::default() };
        let service = ModelService { provider: Provider::OpenAi, address: "http://localhost:8080/v1".into() };
        settings.services.insert("llama".into(), service);
        let decide = ModelChoice { service: "ollama".into(), model: "qwen3-vl:8b".into() };
        settings.models.insert("small".into(), ModelSet { decide, ..ModelSet::default() });
        settings
    }

    #[test]
    fn without_a_file_everything_is_as_usual() {
        let home = tempfile::tempdir().unwrap();
        let file = SettingsFile::new(home.path().join(NAME));
        assert_eq!(file.load().unwrap(), Settings::default());
        file.save(&Settings::default()).unwrap();
        assert!(!file.path().exists(), "there is nothing to write");
    }

    #[test]
    fn everything_survives_the_journey() {
        let (_home, file) = file("");
        file.save(&with_models()).unwrap();
        assert_eq!(file.load().unwrap(), with_models());
        file.save(&Settings::default()).unwrap();
        assert_eq!(file.load().unwrap(), Settings::default());
    }

    #[test]
    fn only_what_has_changed_is_touched() {
        let text = "# Mine.\nkeep_days = 5 # a working week\ntheme = \"dark\"\nmood = \"cosy\"\n\n# At home.\n\
                    [services.ollama]\nprovider = \"ollama\"\n";
        let (_home, file) = file(text);
        let settings = file.load().unwrap();
        file.save(&Settings { keep_days: 9, ..settings }).unwrap();
        assert_eq!(fs::read_to_string(file.path()).unwrap(), text.replace("= 5", "= 9"));
        file.save(&Settings { theme: Theme::Light, notice_minutes: 2, ..file.load().unwrap() }).unwrap();
        let expected = text.replace("= 5", "= 9").replace("\"dark\"", "\"light\"");
        let expected = expected.replace("\"cosy\"\n", "\"cosy\"\nnotice_minutes = 2\n");
        assert_eq!(fs::read_to_string(file.path()).unwrap(), expected);
    }

    #[test]
    fn a_mistake_is_explained_and_not_overwritten() {
        for text in ["keep_days = \"many\"", "keep_days = ", "theme = \"pink\""] {
            let (_home, file) = file(text);
            let error = file.load().unwrap_err().to_string();
            assert!(error.contains("line 1") && !error.contains('\n'), "{error}");
            assert!(file.save(&with_models()).is_err());
            assert_eq!(fs::read_to_string(file.path()).unwrap(), text);
        }
    }
}
