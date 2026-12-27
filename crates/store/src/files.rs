//! Files that only their owner can read, and that are never half written.

use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, Read as _, Write as _};
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _, PermissionsExt as _};
use std::path::Path;

use crate::StoreError;

/// No text that a person writes for us is longer than this.
const LARGEST_TEXT: u64 = 1024 * 1024;

/// Makes a folder that only its owner can look into, with everything above it that is missing.
pub fn private_folder(path: &Path) -> Result<(), StoreError> {
    let make = || {
        DirBuilder::new().recursive(true).mode(0o700).create(path)?;
        // It may have been there already.
        let rights = fs::metadata(path)?.permissions();
        if rights.mode() & 0o077 != 0 {
            fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
        }
        Ok(())
    };
    make().map_err(StoreError::at(path))
}

/// Makes sure that not everybody may write in a folder.
pub fn not_for_everybody(path: &Path) -> Result<(), StoreError> {
    let rights = fs::metadata(path).map_err(StoreError::at(path))?.permissions();
    if rights.mode() & 0o002 == 0 { Ok(()) } else { Err(StoreError::ForEverybody(path.to_owned())) }
}

/// Replaces a file as a whole: whoever reads it sees either the old text or the new one. A link stays a link, since
/// some people keep such files elsewhere.
pub fn write(path: &Path, bytes: &[u8]) -> Result<(), StoreError> {
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let attempt = || {
        let name = target.file_name().ok_or(io::ErrorKind::InvalidInput)?.to_string_lossy();
        let draft = target.with_file_name(format!(".{name}.{}~", std::process::id()));
        let written = (|| {
            let mut file =
                OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&draft)?;
            file.write_all(bytes)?;
            file.sync_all()?;
            fs::rename(&draft, &target)
        })();
        if written.is_err() {
            let _ = fs::remove_file(&draft);
        }
        written
    };
    attempt().map_err(StoreError::at(path))
}

/// Reads a text, or `None` if there is no such file.
pub fn read(path: &Path) -> Result<Option<String>, StoreError> {
    let attempt = || {
        let file = match File::open(path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            file => file?,
        };
        if file.metadata()?.is_dir() {
            return Err(io::Error::other("it is a folder"));
        }
        let mut text = String::new();
        file.take(LARGEST_TEXT + 1).read_to_string(&mut text)?;
        if text.len() as u64 > LARGEST_TEXT {
            return Err(io::Error::other("it is too large"));
        }
        Ok(Some(text))
    };
    attempt().map_err(StoreError::at(path))
}

/// Removes a file, if it is there.
pub fn remove(path: &Path) -> Result<(), StoreError> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(StoreError::at(path)(error)),
        _ => Ok(()),
    }
}

/// Whether this can be the name of a file of ours, without its ending. Names come from clients too, and must not
/// lead anywhere else.
pub fn is_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 120
        && !name.starts_with('.')
        && !name.ends_with('~')
        && !name.chars().any(|character| character.is_control() || matches!(character, '/' | '\\'))
}

/// The files in a folder with this ending: their names without it, in order.
pub fn names(folder: &Path, ending: &str) -> Result<Vec<String>, StoreError> {
    let entries = match fs::read_dir(folder) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries.map_err(StoreError::at(folder))?,
    };
    let mut names: Vec<String> = entries
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter_map(|name| name.strip_suffix(ending).map(str::to_owned))
        .filter(|name| is_name(name))
        .collect();
    names.sort_unstable();
    Ok(names)
}

/// A name for a file made from a title: `Evening lights!` becomes `evening-lights`.
pub fn name_from(title: &str, is_taken: impl Fn(&str) -> bool) -> String {
    let mut name = String::new();
    for character in title.chars().flat_map(char::to_lowercase) {
        if character.is_alphanumeric() {
            name.push(character);
        } else if !name.is_empty() && !name.ends_with('-') {
            name.push('-');
        }
        if name.len() > 60 {
            break;
        }
    }
    let name = name.trim_end_matches('-');
    let name = if name.is_empty() { "task" } else { name };
    if !is_taken(name) {
        return name.to_owned();
    }
    (2..100_000_u32).map(|number| format!("{name}-{number}")).find(|name| !is_taken(name)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_cannot_lead_anywhere_else() {
        for bad in ["", ".", "..", "../x", "a/b", "/etc/passwd", ".hidden", "a\nb", "a\0b", "x~"] {
            assert!(!is_name(bad), "{bad:?}");
        }
        assert!(is_name("evening-lights") && is_name("Überall Licht 2.0"));
    }

    #[test]
    fn titles_become_names_and_no_two_are_the_same() {
        assert_eq!(name_from("Evening lights!", |_| false), "evening-lights");
        assert_eq!(name_from("Größe & Höhe", |_| false), "größe-höhe");
        assert_eq!(name_from("!?", |_| false), "task");
        assert_eq!(name_from("Lights", |name| ["lights", "lights-2"].contains(&name)), "lights-3");
        assert!(is_name(&name_from(&"ä".repeat(500), |_| false)));
    }

    #[test]
    fn only_the_owner_can_read_what_is_written() {
        let home = tempfile::tempdir().unwrap();
        let folder = home.path().join("a/b");
        private_folder(&folder).unwrap();
        let file = folder.join("x.md");
        write(&file, b"one").unwrap();
        write(&file, b"two").unwrap();
        assert_eq!(read(&file).unwrap().as_deref(), Some("two"));
        let rights = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!((rights(&folder), rights(&file)), (0o700, 0o600));
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1, "no drafts are left behind");
    }

    #[test]
    fn a_link_to_a_file_elsewhere_stays_a_link() {
        let home = tempfile::tempdir().unwrap();
        let (real, link) = (home.path().join("real.md"), home.path().join("link.md"));
        fs::write(&real, "old").unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        write(&link, b"new").unwrap();
        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(fs::read_to_string(&real).unwrap(), "new");
    }
}
