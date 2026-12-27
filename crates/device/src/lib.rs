//! One phone: its screen as a list, gestures, the moving image, films, waking and unlocking.
//!
//! [`Phones`] knows which phones are there and opens a [`Session`] with one. A session is a
//! [`Phone`](tactotum_core::ports::Phone) for the pilot, and has everything around a run for the service:
//!
//! ```no_run
//! # async fn example() -> Result<(), Box<dyn std::error::Error>> {
//! use tactotum_device::{Code, Phones, Work};
//!
//! let phones = Phones::open().await?;
//! let id = phones.list()[0].id.clone();
//! let session = phones.session(&id).await?;
//! let camera = session.camera(); // Gets ready meanwhile, and keeps nothing yet.
//! session.unlock(Some(&Code::pin("1234")?)).await?;
//! let work = session.begin(Work::default()).await?; // From here on, a finger on the glass stops it.
//! let film = camera.film("evening-lights.mp4".as_ref(), false);
//! // … the pilot does its work …
//! film.finish().await?;
//! work.end().await;
//! session.lock().await?;
//! # Ok(())
//! # }
//! ```

mod code;
mod filming;
mod helper;
mod image;
mod notice;
mod phones;
mod scrcpy;
mod session;
mod showing;
mod trouble;
mod unlock;
mod work;

pub use code::{BadCode, Code, Kind as CodeKind};
pub use filming::{Camera, Filmed, Filming};
pub use image::{Frame, FrameKind, Viewer};
pub use notice::{Answer, Notice, Posted};
pub use phones::{Nearby, Phones};
pub use session::{News, Session};
pub use showing::Showing;
pub use trouble::Trouble;
pub use unlock::Locked;
pub use work::{Work, Working};
