//! What only the window has to remember. Everything that matters for the tasks is in the settings, which
//! belong to the service.

use std::path::{Path, PathBuf};
use std::{fs, io};

use serde::{Deserialize, Serialize};

/// The sizes of letters that one can choose, in percent.
pub const LETTERS: [u32; 6] = [90, 100, 115, 130, 150, 200];

/// What only the window has to remember.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Remembered {
    /// Whether the first steps have been taken, or left out.
    pub settled_in: bool,
    /// Whether the owner has been told that closing the window does not end the service.
    pub told_about_closing: bool,
    /// How large the letters are, in percent.
    pub letters: u32,
    /// Nothing glides, everything is simply there.
    pub less_motion: bool,
    #[serde(skip)]
    file: Option<PathBuf>,
}

impl Default for Remembered {
    fn default() -> Self {
        Self { settled_in: false, told_about_closing: false, letters: 100, less_motion: false, file: None }
    }
}

impl Remembered {
    /// Reads `window.json` in the folder. A file that is missing or broken is as good as an empty one: the
    /// worst that happens is that the first steps are offered again.
    pub fn load(folder: &Path) -> Self {
        let file = folder.join("window.json");
        let read = fs::read(&file).ok().and_then(|text| serde_json::from_slice(&text).ok());
        let mut remembered = Self { file: Some(file), ..read.unwrap_or_default() };
        remembered.letters = remembered.letters.clamp(LETTERS[0], LETTERS[LETTERS.len() - 1]);
        remembered
    }

    /// Writes it down again.
    pub fn save(&self) -> io::Result<()> {
        let Some(file) = &self.file else { return Ok(()) };
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        // Whole or not at all, even if the computer is switched off now.
        let draft = file.with_extension("json.new");
        fs::write(&draft, serde_json::to_vec_pretty(self)?)?;
        fs::rename(draft, file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_remembered_is_there_the_next_time() {
        let folder = std::env::temp_dir().join(format!("tactotum-window-{}", std::process::id()));
        let mut remembered = Remembered::load(&folder);
        assert!(!remembered.settled_in);
        remembered.settled_in = true;
        remembered.letters = 130;
        remembered.save().unwrap();
        assert_eq!(Remembered::load(&folder), remembered);
        fs::write(folder.join("window.json"), "{ torn").unwrap();
        assert!(!Remembered::load(&folder).settled_in);
        fs::write(folder.join("window.json"), r#"{ "letters": 9000 }"#).unwrap();
        assert_eq!(
            Remembered::load(&folder).letters,
            200,
            "letters that do not fit on any screen help nobody"
        );
        fs::remove_dir_all(folder).unwrap();
    }
}
