//! Starting the service, and ending it.

use std::fs::{File, OpenOptions, TryLockError};
use std::io;
use std::os::unix::fs::OpenOptionsExt as _;
use std::sync::Arc;
use std::time::Duration;

use tactotum_store::{Folders, StoreError};
use tokio::signal::unix::{SignalKind, signal};

use crate::desk::Desk;
use crate::door::Door;
use crate::store::{Store, sentence};
use crate::world::World;
use crate::{clockwork, log, real, watch};

/// How long runs may take to put their phones back when the service ends. systemd waits longer than that.
const FAREWELL: Duration = Duration::from_secs(25);

/// How to run.
#[derive(Debug, Clone, Copy, Default)]
pub struct Options {
    /// Use a made-up phone and a made-up model. Only if it was built in.
    pub pretend: bool,
}

/// Why the service does not start.
#[derive(Debug, thiserror::Error)]
pub enum StartError {
    /// One is enough.
    #[error("Tactotum is running already.")]
    Running,
    /// Something on disk cannot be used.
    #[error("{}", sentence(&.0.to_string()))]
    Store(#[from] StoreError),
    /// Something on disk makes no sense.
    #[error("{0}")]
    Desk(tactotum_protocol::Failure),
    /// Clients could not come in.
    #[error("Nobody could connect to the service: {0}.")]
    Door(io::Error),
    /// The system refuses something that we cannot do without.
    #[error("The service cannot run here: {0}.")]
    System(io::Error),
    /// The made-up phone must not do the tasks of the real one, nor leave its runs among the real ones.
    #[error("Set TACTOTUM_HOME to an empty folder first, so that your own tasks and films stay out of this.")]
    PretendElsewhere,
    /// It was built without the made-up phone.
    #[error("This Tactotum was built without the made-up phone. Build it with “--features pretend”.")]
    NoPretending,
}

/// Runs the service until a client or the system asks it to end.
pub fn run(options: Options) -> Result<(), StartError> {
    if options.pretend && std::env::var_os("TACTOTUM_HOME").is_none_or(|home| home.is_empty()) {
        return Err(StartError::PretendElsewhere);
    }
    let folders = Folders::usual()?;
    folders.prepare()?;
    let _lock = lock(&folders)?;
    log::begin(folders.state());
    let runtime = tokio::runtime::Builder::new_multi_thread()
        // One for what is going on and one for whoever asks meanwhile. At rest, both sleep.
        .worker_threads(2)
        .enable_all()
        .build()
        .map_err(StartError::System)?;
    let ended = runtime.block_on(async {
        let world = if options.pretend { pretended(&folders)? } else { real::world(&folders) };
        live(world, &folders).await
    });
    runtime.shutdown_timeout(Duration::from_secs(2));
    ended
}

#[cfg(any(test, feature = "pretend"))]
fn pretended(folders: &Folders) -> Result<World, StartError> {
    let tasks = tactotum_store::TaskFolder::new(folders.tasks());
    crate::pretend::furnish(&tasks).map_err(StartError::Desk)?;
    Ok(crate::pretend::world())
}

#[cfg(not(any(test, feature = "pretend")))]
const fn pretended(_: &Folders) -> Result<World, StartError> {
    Err(StartError::NoPretending)
}

/// Whoever holds this file is the service. The system lets go of it even after a crash.
fn lock(folders: &Folders) -> Result<File, StartError> {
    let file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .mode(0o600)
        .open(folders.state().join("lock"))
        .map_err(StartError::System)?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(StartError::Running),
        Err(TryLockError::Error(error)) => Err(StartError::System(error)),
    }
}

async fn live(world: World, folders: &Folders) -> Result<(), StartError> {
    let mut phones = world.phones.watch();
    let desk = Desk::open(world, Store::open(folders)?).map_err(StartError::Desk)?;
    let door = Door::open(&tactotum_protocol::address()).map_err(StartError::Door)?;
    let mut ask_to_end = signal(SignalKind::terminate()).map_err(StartError::System)?;
    let mut interrupt = signal(SignalKind::interrupt()).map_err(StartError::System)?;
    let watching = tokio::spawn(watch::run(desk.clone()));
    let ticking = tokio::spawn(clockwork::run(desk.clone()));
    let telling = tokio::spawn({
        let desk = desk.clone();
        async move {
            while phones.changed().await.is_ok() {
                desk.phones_have_changed().await;
            }
        }
    });
    tokio::select! {
        () = door.receive(&desk) => {}
        _ = ask_to_end.recv() => desk.leave(),
        _ = interrupt.recv() => desk.leave(),
    }
    // Nobody comes in any more, and the next service may open its own door.
    drop(door);
    let _ = tokio::time::timeout(FAREWELL, all_put_back(&desk)).await;
    for task in [watching, ticking, telling] {
        task.abort();
    }
    Ok(())
}

/// Waits until every phone is back in the state in which it was found.
async fn all_put_back(desk: &Arc<Desk>) {
    let mut news = desk.listen();
    while !desk.state().running.is_empty() {
        let _ = tokio::time::timeout(Duration::from_millis(500), news.recv()).await;
    }
}
