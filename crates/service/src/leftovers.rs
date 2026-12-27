//! Leaving nothing behind.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use tactotum_protocol::Failure;
use tactotum_store::{Films, Folders};

use crate::real::SystemKeyring;
use crate::store::{failure, told};

/// Everything that Tactotum ever writes, by name. Its folders may be folders that somebody uses for other things
/// too, if they come from `TACTOTUM_HOME`, so nothing goes that is not known.
const IN_SETTINGS: [&str; 3] = ["settings.toml", "window.json", "autostart.desktop"];
const IN_DATA: [&str; 3] = ["tactotum.sqlite", "tactotum.sqlite-wal", "tactotum.sqlite-shm"];
/// The window starts together with the desktop if its owner wants that. In the folder for the settings of all programs.
const AUTOSTART: &str = "autostart/tactotum.desktop";
const IN_STATE: [&str; 4] = ["runs", "tactotum.log", "tactotum.old.log", "lock"];

/// What there is on this computer because of Tactotum, but for the program itself.
#[derive(Debug)]
pub struct Leftovers {
    /// Files and folders, and how large they are in bytes.
    pub places: Vec<(PathBuf, u64)>,
    /// How many secrets there are in the keyring.
    pub secrets: usize,
    /// They go if nothing else is in them.
    folders: Vec<PathBuf>,
    keyring: SystemKeyring,
}

/// Looks for everything.
pub async fn leftovers() -> Result<Leftovers, Failure> {
    let folders = Folders::usual().map_err(told)?;
    let keyring = SystemKeyring::new(folders.all()[0]);
    // Without a keyring, there is nothing in it.
    let secrets = keyring.count().await.unwrap_or_default();
    let (places, folders) = inside(&folders);
    Ok(Leftovers { places, secrets, folders, keyring })
}

fn inside(folders: &Folders) -> (Vec<(PathBuf, u64)>, Vec<PathBuf>) {
    let [settings, data, state] = folders.all();
    let join = |folder: &Path, names: &[&str]| names.iter().map(|name| folder.join(name)).collect::<Vec<_>>();
    let texts = [folders.tasks(), folders.notebooks()].into_iter().flat_map(|folder| texts(&folder));
    let known =
        join(settings, &IN_SETTINGS).into_iter().chain(join(data, &IN_DATA)).chain(join(state, &IN_STATE));
    // With a home of its own, it lies among the settings.
    let own_home = data.starts_with(settings);
    let autostart = settings.parent().filter(|_| !own_home).map(|all| all.join(AUTOSTART));
    let written = [folders.tasks(), folders.notebooks(), settings.to_owned(), data.to_owned()];
    let drafts = written.iter().flat_map(|folder| drafts(folder));
    let known = texts.chain(known).chain(autostart).chain(drafts);
    let places = known.filter(|path| path.symlink_metadata().is_ok());
    let places = places.map(|path| (path.clone(), size(&path))).collect();
    (
        places,
        vec![folders.tasks(), folders.notebooks(), data.to_owned(), state.to_owned(), settings.to_owned()],
    )
}

/// The tasks or notebooks in a folder. Other files in it are not ours.
fn texts(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
    let mut texts: Vec<PathBuf> = entries
        .filter(|path| path.extension().is_some_and(|ending| ending == "md") && !path.is_dir())
        .collect();
    texts.sort_unstable();
    texts
}

/// What a program of ours was writing when it was ended, before it took the place of the file: `.settings.toml.4711~`.
fn drafts(folder: &Path) -> Vec<PathBuf> {
    let is_ours = |name: &str| {
        let draft = name.strip_prefix('.').and_then(|name| name.strip_suffix('~'));
        draft.and_then(|draft| draft.rsplit_once('.')).is_some_and(|(file, process)| {
            let known = IN_SETTINGS.contains(&file)
                || IN_DATA.contains(&file)
                || Path::new(file).extension().is_some_and(|ending| ending == "md");
            known && !process.is_empty() && process.bytes().all(|byte| byte.is_ascii_digit())
        })
    };
    let entries = fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
    let mut drafts: Vec<PathBuf> =
        entries.filter(|path| path.file_name().and_then(|name| name.to_str()).is_some_and(is_ours)).collect();
    drafts.sort_unstable();
    drafts
}

fn size(path: &Path) -> u64 {
    match fs::symlink_metadata(path) {
        Ok(about) if about.is_dir() => {
            fs::read_dir(path).into_iter().flatten().flatten().map(|entry| size(&entry.path())).sum()
        }
        Ok(about) => about.len(),
        Err(_) => 0,
    }
}

impl Leftovers {
    /// There is nothing.
    pub fn is_empty(&self) -> bool {
        self.places.is_empty() && self.secrets == 0
    }

    /// Deletes all of it. The service must not be running.
    pub async fn delete(&self) -> Result<(), Failure> {
        // The files go even if the keyring is locked.
        let secrets = if self.secrets > 0 { self.keyring.forget_all().await } else { Ok(()) };
        delete_files(&self.places, &self.folders)
            .map_err(|error| failure(format!("not everything could be deleted: {error}"), None))?;
        secrets
    }
}

fn delete_files(places: &[(PathBuf, u64)], folders: &[PathBuf]) -> io::Result<()> {
    for (path, _) in places {
        // A link goes, what it leads to stays.
        let gone = if path.symlink_metadata().is_ok_and(|about| about.is_dir()) {
            delete_runs(path)
        } else {
            fs::remove_file(path)
        };
        match gone {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    for folder in folders {
        // Somebody else's files are none of our business, and then this fails.
        let _ = fs::remove_dir(folder);
    }
    Ok(())
}

/// The only folder that is deleted with what is in it. What is not called like a run stays, and the folder with it.
fn delete_runs(folder: &Path) -> io::Result<()> {
    let films = Films::new(folder.to_owned());
    for run in films.runs() {
        films.delete(&run).map_err(io::Error::other)?;
    }
    let _ = fs::remove_dir(folder);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_left_but_what_is_not_ours() {
        let home = tempfile::tempdir().unwrap();
        let ours = home.path().join("tactotum");
        let folders = Folders::in_one(&ours);
        folders.prepare().unwrap();
        fs::create_dir(folders.runs().join("20261227-193000-000")).unwrap();
        for file in
            ["settings.toml", "tasks/lights.md", "data/tactotum.sqlite", "state/lock", "data/notebooks/x.md"]
        {
            fs::write(ours.join(file), "12345").unwrap();
        }
        for file in ["holiday.txt", "tasks/README"] {
            fs::write(ours.join(file), "mine").unwrap();
        }
        let (places, all) = inside(&folders);
        assert_eq!(places.iter().map(|(_, bytes)| bytes).sum::<u64>(), 25);
        delete_files(&places, &all).unwrap();
        assert!(ours.join("holiday.txt").exists() && ours.join("tasks/README").exists());
        assert!(
            !ours.join("data").exists()
                && !ours.join("state").exists()
                && !ours.join("tasks/lights.md").exists()
        );
        fs::remove_file(ours.join("holiday.txt")).unwrap();
        fs::remove_file(ours.join("tasks/README")).unwrap();
        delete_files(&[], &all).unwrap();
        assert!(!ours.exists());
    }

    #[test]
    fn what_was_being_written_when_the_service_was_ended_goes_too() {
        let home = tempfile::tempdir().unwrap();
        let ours = home.path().join("tactotum");
        let folders = Folders::in_one(&ours);
        folders.prepare().unwrap();
        for file in ["data/.tactotum.sqlite.5213~", ".settings.toml.7~", "tasks/.lights.md.12~"] {
            fs::write(ours.join(file), "12345").unwrap();
        }
        let of_others = [".holiday.txt.12~", "tasks/.lights.md.swp~", "tasks/lights.md~"];
        for file in of_others {
            fs::write(ours.join(file), "mine").unwrap();
        }
        let (places, all) = inside(&folders);
        let drafts = places.iter().filter(|(path, _)| path.to_string_lossy().ends_with('~'));
        assert_eq!(drafts.count(), 3, "{places:?}");
        delete_files(&places, &all).unwrap();
        assert!(!ours.join("data").exists());
        assert!(of_others.iter().all(|file| ours.join(file).exists()));
    }

    #[test]
    fn the_window_does_not_start_any_more() {
        let home = tempfile::tempdir().unwrap();
        let file = home.path().join(AUTOSTART);
        fs::create_dir(home.path().join("autostart")).unwrap();
        fs::write(&file, "[Desktop Entry]").unwrap();
        let usual = Folders::told_by(|name| match name {
            "HOME" => Some(home.path().join("ada")),
            "XDG_CONFIG_HOME" => Some(home.path().to_owned()),
            _ => None,
        });
        assert_eq!(inside(&usual.unwrap()).0.first().map(|(path, _)| path), Some(&file));
        // One with a home of its own has nothing to do with it, whatever that home is called.
        assert_eq!(inside(&Folders::in_one(&home.path().join("tactotum"))).0, []);
    }

    #[test]
    fn what_a_link_leads_to_stays() {
        let home = tempfile::tempdir().unwrap();
        let folders = Folders::in_one(&home.path().join("tactotum"));
        folders.prepare().unwrap();
        let elsewhere = home.path().join("elsewhere.md");
        fs::write(&elsewhere, "mine").unwrap();
        std::os::unix::fs::symlink(&elsewhere, folders.tasks().join("linked.md")).unwrap();
        let (places, all) = inside(&folders);
        delete_files(&places, &all).unwrap();
        assert!(elsewhere.exists() && !home.path().join("tactotum").exists());
    }
}
