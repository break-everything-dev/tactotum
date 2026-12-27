//! Waiting for something that the kernel tells through a file descriptor.

use std::io;
use std::os::fd::OwnedFd;

use tokio::io::unix::AsyncFd;

/// Lets the runtime wait for it.
#[expect(
    deprecated,
    reason = "the new way is `unsafe`, for types that may close their descriptor early. An `OwnedFd` cannot: it is \
              open for as long as the answer lives"
)]
pub fn waiting_for(descriptor: OwnedFd) -> io::Result<AsyncFd<OwnedFd>> {
    AsyncFd::new(descriptor)
}
