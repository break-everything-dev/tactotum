//! Talks to the ADB server: shells, files, sockets on the phone, pairing, who is connected.
//!
//! The server is a program that runs in the background and keeps the connections to the phones. We speak its own
//! language over a local socket, so that no process has to be started for each command. The program `adb` itself is
//! only needed to start the server when nobody has done so.

mod address;
mod device;
mod error;
mod known;
mod program;
mod server;
mod shell;
mod stream;
mod sync;
mod wifi;

pub use address::Address;
pub use device::Device;
pub use error::Error;
pub use known::{Known, State, Watch};
pub use server::Server;
pub use shell::{Output, Process, Said};
pub use stream::Stream;
pub use sync::Stat;
pub use wifi::{Service, ServiceKind};
