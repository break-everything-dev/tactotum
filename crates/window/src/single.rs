//! One window for each home: whoever starts a second one means the first.

use std::os::unix::fs::PermissionsExt as _;
use std::os::unix::net::{UnixListener, UnixStream};
use std::{fs, io, thread};

use tactotum_protocol::window_address;

/// Brings the window that is already there to the front, and says whether there is one.
pub fn call_the_first() -> bool {
    UnixStream::connect(window_address()).is_ok()
}

/// Calls the function whenever somebody starts a second window. The thread sleeps in between.
pub fn wait_for_others(called: impl Fn() + Send + 'static) -> io::Result<()> {
    let address = window_address();
    if let Some(folder) = address.parent() {
        fs::create_dir_all(folder)?;
    }
    // Nobody has answered there, so what is left lying about belongs to a window that has crashed.
    if address.exists() {
        fs::remove_file(&address)?;
    }
    let door = UnixListener::bind(&address)?;
    fs::set_permissions(&address, fs::Permissions::from_mode(0o600))?;
    thread::spawn(move || {
        // Whoever starts a second window hangs up without a word.
        for _ in door.incoming().flatten() {
            called();
        }
    });
    Ok(())
}
