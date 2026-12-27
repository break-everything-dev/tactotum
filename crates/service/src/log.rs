//! What is written down for whoever looks for a mistake.
//!
//! Never what is on a screen, what a task says or what a model answers, unless somebody has asked for `debug`:
//! people send these files to strangers.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tracing_subscriber::filter::LevelFilter;

/// The variable that says how much is written: off, error, warn, info or debug.
pub const VARIABLE: &str = "TACTOTUM_LOG";
/// Bytes. When a file has reached this size, it takes the place of the old one, and a new one begins.
const LARGEST: u64 = 512 * 1024;

/// Begins to write into that folder. The file is made with the first line.
pub fn begin(folder: &Path) {
    let level =
        std::env::var(VARIABLE).ok().and_then(|level| level.parse().ok()).unwrap_or(LevelFilter::WARN);
    let book = Book { file: folder.join("tactotum.log"), open: None };
    // It fails if somebody has begun already, as happens in tests.
    let _ = tracing_subscriber::fmt()
        .with_max_level(level)
        .with_ansi(false)
        .with_target(false)
        .with_writer(Mutex::new(book))
        .try_init();
    std::panic::set_hook(Box::new(|failure| {
        // What it says is left out, since it may contain what was on a screen.
        let place = failure.location().map(ToString::to_string).unwrap_or_default();
        tracing::error!(place, "something has failed that must not fail");
    }));
}

/// A file that never becomes too large.
struct Book {
    file: PathBuf,
    open: Option<(File, u64)>,
}

impl Write for Book {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.open.as_ref().is_some_and(|(_, length)| *length > LARGEST) {
            self.open = None;
            fs::rename(&self.file, self.file.with_extension("old.log"))?;
        }
        if self.open.is_none() {
            let file = OpenOptions::new().create(true).append(true).mode(0o600).open(&self.file)?;
            let length = file.metadata()?.len();
            self.open = Some((file, length));
        }
        let Some((file, length)) = &mut self.open else { return Ok(0) };
        let count = file.write(bytes)?;
        *length += count as u64;
        Ok(count)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.open.as_mut().map_or(Ok(()), |(file, _)| file.flush())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_never_becomes_too_large() {
        let home = tempfile::tempdir().unwrap();
        let mut book = Book { file: home.path().join("tactotum.log"), open: None };
        for _ in 0..3000 {
            book.write_all(&[b'x'; 1000]).unwrap();
        }
        let sizes: Vec<u64> =
            fs::read_dir(home.path()).unwrap().map(|file| file.unwrap().metadata().unwrap().len()).collect();
        assert_eq!(sizes.len(), 2);
        assert!(sizes.iter().all(|&size| size <= LARGEST + 1000), "{sizes:?}");
    }
}
