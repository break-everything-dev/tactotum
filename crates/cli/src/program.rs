//! The program itself, as `install.sh` of the package has put it on this computer.

use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};
use std::{fs, io};

use rustix::process::{Pid, Signal, getuid, kill_process};

/// What `install.sh` writes beside the program: every file that it has made and every folder, one on each line, folders
/// with a slash at the end.
const LIST: &str = "installed.txt";
const WINDOW: &str = "tactotum-window";

/// What there is of the program on this computer.
#[derive(Debug)]
pub struct Installed {
    /// Where most of it is.
    pub place: PathBuf,
    /// How large all of it is.
    pub bytes: u64,
    files: Vec<PathBuf>,
    folders: Vec<PathBuf>,
}

/// What `install.sh` has made, if this program came with it.
pub fn installed() -> Option<Installed> {
    read(std::env::current_exe().ok()?.parent()?)
}

/// The files of a program that came in another way. Only whoever has put them there may delete them.
pub fn by_hand() -> Vec<PathBuf> {
    let Ok(own) = std::env::current_exe() else { return Vec::new() };
    let window = own.with_file_name(WINDOW);
    [own, window].into_iter().filter(|file| file.exists()).collect()
}

fn read(place: &Path) -> Option<Installed> {
    let list = fs::read_to_string(place.join(LIST)).ok()?;
    let ours = |line: &&str| {
        let path = Path::new(line);
        path.is_absolute() && !path.components().any(|part| part == Component::ParentDir)
    };
    let (mut folders, files): (Vec<_>, Vec<_>) =
        list.lines().filter(ours).partition(|line| line.ends_with('/'));
    // What is inside goes first.
    folders.sort_unstable_by_key(|folder| std::cmp::Reverse(folder.len()));
    let files: Vec<PathBuf> = files.into_iter().map(PathBuf::from).collect();
    let size = |file: &PathBuf| file.symlink_metadata().map_or(0, |about| about.len());
    Some(Installed {
        place: place.to_owned(),
        bytes: files.iter().map(size).sum(),
        files,
        folders: folders.into_iter().map(PathBuf::from).collect(),
    })
}

impl Installed {
    /// Deletes it. Folders stay if somebody else has put something into them.
    pub fn delete(&self) -> io::Result<()> {
        for file in &self.files {
            match fs::remove_file(file) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
                _ => {}
            }
        }
        for folder in &self.folders {
            let _ = fs::remove_dir(folder);
        }
        Ok(())
    }
}

/// Ends the windows that belong to this program. An open one would start the service again.
pub fn close_windows() {
    let Some(window) = std::env::current_exe().ok().map(|own| own.with_file_name(WINDOW)) else { return };
    let begun = Instant::now();
    loop {
        let open = running(&window);
        if open.is_empty() || begun.elapsed() > Duration::from_secs(5) {
            return;
        }
        for process in open {
            // It may have ended in the meantime.
            let _ = kill_process(process, Signal::TERM);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The processes of this user that run a program, or an older version of it that has been replaced since.
fn running(program: &Path) -> Vec<Pid> {
    use std::os::unix::fs::MetadataExt as _;
    let mut replaced = program.as_os_str().to_owned();
    replaced.push(" (deleted)"); // This is how Linux puts it.
    let is_it = |runs: PathBuf| runs == program || runs.as_os_str() == replaced;
    let processes = fs::read_dir("/proc").into_iter().flatten().flatten();
    let ours = processes.filter(|process| {
        process.metadata().is_ok_and(|about| about.uid() == getuid().as_raw())
            && fs::read_link(process.path().join("exe")).is_ok_and(is_it)
    });
    ours.filter_map(|process| Pid::from_raw(process.file_name().to_str()?.parse().ok()?)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_installed_goes_and_what_others_have_put_beside_it_stays() {
        let home = tempfile::tempdir().unwrap();
        let place = home.path().join("lib/tactotum");
        fs::create_dir_all(place.join("qt")).unwrap();
        fs::create_dir_all(home.path().join("share/icons")).unwrap();
        for file in
            ["lib/tactotum/tactotum", "lib/tactotum/qt/lib.so", "share/icons/tactotum.svg", "share/other"]
        {
            fs::write(home.path().join(file), "12345").unwrap();
        }
        assert!(read(&place).is_none(), "built from source, there is nothing to go by");

        let at = |name: &str| format!("{}/{name}", home.path().display());
        let list = [
            at("lib/"),
            at("lib/tactotum/"),
            at("lib/tactotum/installed.txt"),
            at("lib/tactotum/qt/"),
            at("lib/tactotum/qt/lib.so"),
            at("lib/tactotum/tactotum"),
            at("share/"),
            at("share/gone.txt"),
            at("share/icons/"),
            at("share/icons/tactotum.svg"),
            at("lib/../share/other"),
            "share/other".to_owned(),
        ];
        fs::write(place.join(LIST), list.join("\n")).unwrap();
        let installed = read(&place).unwrap();
        assert!(installed.bytes > 15);
        installed.delete().unwrap();
        assert!(!home.path().join("lib").exists() && !home.path().join("share/icons").exists());
        assert!(home.path().join("share/other").exists());
    }

    #[test]
    #[ignore = "needs somebody who ends it: the test below"]
    fn waits_until_it_is_ended() {
        io::stdin().read_line(&mut String::new()).unwrap();
    }

    #[test]
    fn a_program_that_runs_is_found_even_if_a_newer_one_has_taken_its_place() {
        let place = tempfile::tempdir().unwrap();
        let program = place.path().join("program");
        // This one itself: some programs of the system look at the name of their file, and end if it has changed.
        fs::copy(std::env::current_exe().unwrap(), &program).unwrap();
        let mut process = std::process::Command::new(&program)
            .args(["--ignored", "--exact", "program::tests::waits_until_it_is_ended"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let is_found = || {
            let found = running(&program);
            found.iter().any(|one| one.as_raw_nonzero().get().unsigned_abs() == process.id())
        };
        assert!(is_found());
        fs::remove_file(&program).unwrap();
        fs::write(&program, "newer").unwrap();
        assert!(is_found());
        assert_eq!(running(&program.with_file_name("another")), []);
        process.kill().unwrap();
        process.wait().unwrap();
    }
}
