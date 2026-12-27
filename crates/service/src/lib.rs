//! The service: keeps the time, runs tasks on phones, and answers the window and the command line.
//!
//! There is one for each user. [`run`] starts it and comes back when it is asked to end. Inside, the
//! `desk` knows how everything stands and answers requests; the `clockwork` sleeps until something is due; a
//! `runner` does one run from waking the phone to locking it again. Everything outside is behind the traits in
//! `world`, so that all of it runs against a made-up phone too.

mod agenda;
mod clock;
mod clockwork;
mod desk;
mod door;
#[cfg(test)]
mod drafts_tests;
mod kernel;
mod leftovers;
mod log;
#[cfg(test)]
mod morning_tests;
mod notices;
mod pictures;
#[cfg(any(test, feature = "pretend"))]
mod pretend;
mod real;
mod runner;
mod start;
mod store;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod unlocking_tests;
mod watch;
mod words;
mod world;

pub use leftovers::{Leftovers, leftovers};
pub use log::VARIABLE as LOG_VARIABLE;
#[cfg(any(test, feature = "pretend"))]
pub use pretend::serve_model;
pub use start::{Options, StartError, run};
