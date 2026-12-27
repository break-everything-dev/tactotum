//! Notices when somebody changes the task files or the settings with an editor, or takes the laptop to another time
//! zone.

use std::ffi::OsStr;
use std::io;
use std::mem::MaybeUninit;
use std::os::fd::OwnedFd;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use rustix::fs::inotify::{self, CreateFlags, ReadFlags, WatchFlags};
use tokio::io::unix::AsyncFd;

use crate::desk::Desk;

/// Editors write a file in several steps. Wait until they are done.
const CALM: Duration = Duration::from_millis(150);

/// Watches until the service ends.
pub async fn run(desk: Arc<Desk>) {
    loop {
        match watch(&desk).await {
            Ok(()) => return,
            Err(error) => tracing::warn!(%error, "changes to files are only noticed after a restart"),
        }
        // A folder was moved away, perhaps. Look again later.
        tokio::select! {
            () = tokio::time::sleep(Duration::from_mins(10)) => {}
            () = desk.left() => return,
        }
    }
}

async fn watch(desk: &Arc<Desk>) -> io::Result<()> {
    let folders = &desk.store.folders;
    let settings = folders.settings_file();
    let kernel = inotify::init(CreateFlags::CLOEXEC | CreateFlags::NONBLOCK)?;
    let edits = WatchFlags::CLOSE_WRITE | WatchFlags::MOVED_TO | WatchFlags::MOVED_FROM | WatchFlags::DELETE;
    let gone = WatchFlags::MOVE_SELF | WatchFlags::DELETE_SELF;
    let tasks = inotify::add_watch(&kernel, folders.tasks(), edits | gone)?;
    if let Some(folder) = settings.parent() {
        inotify::add_watch(&kernel, folder, edits)?;
    }
    let notebooks = inotify::add_watch(&kernel, folders.notebooks(), edits)?;
    // `/etc/localtime` is replaced when the time zone changes. Not every system lets us look.
    let zone = inotify::add_watch(&kernel, "/etc", WatchFlags::MOVED_TO | WatchFlags::CREATE).ok();
    let kernel = crate::kernel::waiting_for(kernel)?;
    loop {
        let mut changed = Changed::default();
        tokio::select! {
            first = next(&kernel, |id, name| changed.note(id, name, tasks, notebooks, zone, &settings)) => first?,
            () = desk.left() => return Ok(()),
        }
        loop {
            let more = next(&kernel, |id, name| changed.note(id, name, tasks, notebooks, zone, &settings));
            match tokio::time::timeout(CALM, more).await {
                Ok(result) => result?,
                Err(_) => break,
            }
        }
        if changed.gone {
            return Err(io::Error::other("the folder with the tasks is gone"));
        }
        if changed.zone {
            jiff::tz::reset_system_time_zone_cache();
            desk.agenda_changed.notify_one();
            desk.tell(tactotum_protocol::News::Tasks);
        }
        if changed.settings {
            desk.read_settings();
        }
        if changed.notebooks {
            desk.tell(tactotum_protocol::News::Notebooks);
        }
        if changed.tasks
            && let Err(failure) = desk.read_tasks()
        {
            tracing::warn!(%failure, "the tasks could not be read");
            desk.tell(tactotum_protocol::News::Problem(failure));
        }
    }
}

#[derive(Debug, Default)]
struct Changed {
    tasks: bool,
    notebooks: bool,
    settings: bool,
    zone: bool,
    gone: bool,
}

impl Changed {
    fn note(
        &mut self,
        id: i32,
        event: (ReadFlags, &OsStr),
        tasks: i32,
        notebooks: i32,
        zone: Option<i32>,
        settings: &Path,
    ) {
        let (what, name) = event;
        self.gone |= what.intersects(ReadFlags::MOVE_SELF | ReadFlags::DELETE_SELF);
        // Drafts of editors and of ourselves say nothing yet.
        let ours =
            Path::new(name).extension() == Some(OsStr::new("md")) && !name.as_bytes().starts_with(b".");
        // If the kernel has lost count, look at everything.
        let lost = what.contains(ReadFlags::QUEUE_OVERFLOW);
        self.tasks |= lost || (id == tasks && ours);
        self.notebooks |= lost || (id == notebooks && ours);
        self.zone |= zone == Some(id) && name == "localtime";
        self.settings |= lost || Some(name) == settings.file_name();
    }
}

/// Waits for the next changes and hands them over.
async fn next(kernel: &AsyncFd<OwnedFd>, mut each: impl FnMut(i32, (ReadFlags, &OsStr))) -> io::Result<()> {
    loop {
        let mut ready = kernel.readable().await?;
        let mut space = [MaybeUninit::uninit(); 4096];
        let read = ready.try_io(|kernel| {
            let mut events = inotify::Reader::new(kernel.get_ref(), &mut space);
            loop {
                let event = events.next()?;
                let name =
                    event.file_name().map_or(OsStr::new(""), |name| OsStr::from_bytes(name.to_bytes()));
                each(event.wd(), (event.events(), name));
                if events.is_buffer_empty() {
                    return Ok(());
                }
            }
        });
        if let Ok(result) = read {
            return result;
        }
    }
}
