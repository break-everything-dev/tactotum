//! The door: where clients come in.
//!
//! It is a socket in a folder that belongs to the user alone. Whoever comes in all the same must be the same user.

use std::io;
use std::os::fd::AsFd as _;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde::Deserialize;
use tactotum_core::phone::PhoneId;
use tactotum_protocol::{Call, Failure, Line, News, Reply, Request, VERSION};
use tokio::io::{AsyncBufReadExt as _, AsyncReadExt as _, AsyncWriteExt as _, BufReader};
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::{broadcast, mpsc, oneshot};
use zeroize::Zeroize as _;

use crate::desk::{Caller, Desk};
use crate::pictures::Pictures;
use crate::store::{failure, phone_trouble};
use crate::world::View;

/// The longest line, in bytes. No task and no notebook comes near it.
const LONGEST: u64 = 4 * 1024 * 1024;
/// So many answers may wait for a client that does not read them.
const WAITING: usize = 256;
/// A client that takes nothing for this long is given up.
const PATIENCE: Duration = Duration::from_secs(10);

/// An open door. It is taken away when it is dropped.
#[derive(Debug)]
pub struct Door {
    listener: UnixListener,
    address: PathBuf,
}

impl Door {
    /// Opens it. Only the service that holds the lock may do this, since whatever was there before is replaced.
    pub fn open(address: &Path) -> io::Result<Self> {
        if let Some(folder) = address.parent() {
            std::fs::create_dir_all(folder)?;
        }
        match std::fs::remove_file(address) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        let listener = UnixListener::bind(address)?;
        std::fs::set_permissions(address, std::fs::Permissions::from_mode(0o600))?;
        Ok(Self { listener, address: address.to_owned() })
    }

    /// Lets clients in until the service ends.
    pub async fn receive(&self, desk: &Arc<Desk>) {
        loop {
            let guest = tokio::select! {
                guest = self.listener.accept() => guest,
                () = desk.left() => return,
            };
            match guest {
                Ok((stream, _)) if is_ours(&stream) => {
                    let desk = desk.clone();
                    tokio::spawn(async move { serve(stream, desk).await });
                }
                Ok(_) => tracing::warn!("somebody else has knocked and was turned away"),
                Err(error) => {
                    tracing::warn!(%error, "a client could not come in");
                    // If the system has run out of something, asking again at once does not help.
                    tokio::time::sleep(Duration::from_millis(200)).await;
                }
            }
        }
    }
}

impl Drop for Door {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.address);
    }
}

fn is_ours(stream: &UnixStream) -> bool {
    stream.peer_cred().is_ok_and(|peer| peer.uid() == rustix::process::getuid().as_raw())
}

/// Talks to one client until it leaves.
async fn serve(stream: UnixStream, desk: Arc<Desk>) {
    let (reading, mut writing) = stream.into_split();
    let mut reading = BufReader::new(reading);
    let (out, mut outbox) = mpsc::channel::<Letter>(WAITING);
    let writer = tokio::spawn(async move {
        while let Some(Letter { line, last }) = outbox.recv().await {
            if write_line(&mut writing, &line).await.is_err() {
                return None;
            }
            if let Some(last) = last {
                stay_open_to_the_end(writing);
                let _ = last.send(());
                return None;
            }
        }
        Some(writing)
    });
    let mirror = tokio::select! {
        mirror = listen(&mut reading, &out, &desk) => mirror,
        () = desk.left() => None,
    };
    drop(out);
    let Some(mirror) = mirror else { return };
    // Whoever watches gets nothing but frames, once the last line has been written.
    if let Ok(Some(writing)) = writer.await {
        watch(&mut reading, writing, &desk, &mirror).await;
    }
}

/// Leaves it to the system to hang up, when it clears up after this program. So whoever has asked for the end learns
/// from it that every phone has been given back, everything is written and the next service may begin.
fn stay_open_to_the_end(writing: OwnedWriteHalf) {
    if let Ok(line) = writing.as_ref().as_fd().try_clone_to_owned() {
        std::mem::forget(line);
    }
    // Otherwise it says goodbye now.
    writing.forget();
}

/// A line on its way to a client.
struct Letter {
    line: Line,
    /// Nothing comes after it. Hears when it has been written.
    last: Option<oneshot::Sender<()>>,
}

impl From<Line> for Letter {
    fn from(line: Line) -> Self {
        Self { line, last: None }
    }
}

struct Mirror {
    phone: PhoneId,
    longest: u32,
    /// The client can decode it.
    h264: bool,
}

/// Reads calls and has them answered, until the client leaves or wants to watch a phone.
async fn listen(
    reading: &mut BufReader<OwnedReadHalf>,
    out: &mpsc::Sender<Letter>,
    desk: &Arc<Desk>,
) -> Option<Mirror> {
    let mut line = Vec::new();
    let mut knows_us = false;
    let mut hears_news = false;
    let caller = Arc::new(Caller::default());
    loop {
        line.clear();
        match (&mut *reading).take(LONGEST).read_until(b'\n', &mut line).await {
            Ok(_) if line.ends_with(b"\n") => {}
            _ => return None,
        }
        let read = serde_json::from_slice(&line);
        if let Err(error) = &read {
            refuse(&line, out, error).await;
        }
        // There may have been a code or a key in it.
        line.zeroize();
        let Ok(call): Result<Call, _> = read else { continue };
        let id = call.id;
        let answer = |result| Line::Reply { id, result };
        match call.request {
            Request::Hello { version } if version != VERSION => {
                let versions = failure(
                    "this program and the service that is running are of different versions",
                    "Restart the service: “tactotum service restart”.",
                );
                let _ = out.send(answer(Err(versions)).into()).await;
                return None;
            }
            Request::Hello { .. } => knows_us = true,
            _ if !knows_us => {
                let _ = out.send(answer(Err(failure("the first thing to say is hello", None))).into()).await;
                return None;
            }
            Request::Subscribe if !hears_news => {
                hears_news = true;
                // First listen, then look: so nothing is missed in between.
                tokio::spawn(pass_on(desk.listen(), out.clone()));
            }
            Request::Quit => {
                // The answer comes first, since the connection ends with the service.
                let (last, is_written) = oneshot::channel();
                let _ = out.send(Letter { line: answer(Ok(Reply::Done)), last: Some(last) }).await;
                let _ = is_written.await;
                desk.leave();
                return None;
            }
            Request::Mirror { phone, longest, h264 } => match desk.handset(&phone).await {
                Ok(_) => {
                    let _ = out.send(answer(Ok(Reply::Done)).into()).await;
                    return Some(Mirror { phone, longest, h264 });
                }
                Err(failure) => {
                    let _ = out.send(answer(Err(failure)).into()).await;
                    continue;
                }
            },
            _ => {}
        }
        let (desk, out, caller) = (desk.clone(), out.clone(), caller.clone());
        tokio::spawn(async move {
            let result = desk.ask(call.request, &caller).await;
            let _ = out.send(Line::Reply { id, result }.into()).await;
        });
    }
}

/// A line that cannot be read. If it has a number, somebody is waiting for an answer.
async fn refuse(line: &[u8], out: &mpsc::Sender<Letter>, error: &serde_json::Error) {
    #[derive(Deserialize)]
    struct Numbered {
        id: u64,
    }
    if let Ok(Numbered { id }) = serde_json::from_slice(line) {
        // What serde says may quote what was sent, and that may be a secret.
        tracing::warn!(line = error.line(), column = error.column(), "a request could not be read");
        let what = failure(
            "the service does not understand this request",
            "Both programs should be of one version.",
        );
        let _ = out.send(Line::Reply { id, result: Err(what) }.into()).await;
    }
}

/// Passes news on. Whoever is too slow is told to ask again for everything.
async fn pass_on(mut news: broadcast::Receiver<News>, out: mpsc::Sender<Letter>) {
    loop {
        let lines = match news.recv().await {
            Ok(news) => vec![news],
            Err(broadcast::error::RecvError::Lagged(_)) => vec![News::Tasks, News::Notebooks, News::Settings],
            Err(broadcast::error::RecvError::Closed) => return,
        };
        for news in lines {
            if out.send(Line::News(news).into()).await.is_err() {
                return;
            }
        }
    }
}

async fn write_line(writing: &mut OwnedWriteHalf, line: &Line) -> io::Result<()> {
    let mut bytes = serde_json::to_vec(line)?;
    bytes.push(b'\n');
    tokio::time::timeout(PATIENCE, writing.write_all(&bytes)).await?
}

/// Sends the moving image of a phone until the client hangs up.
async fn watch(
    reading: &mut BufReader<OwnedReadHalf>,
    mut writing: OwnedWriteHalf,
    desk: &Arc<Desk>,
    mirror: &Mirror,
) {
    let shown = async {
        let handset = desk.handset(&mirror.phone).await?;
        let mut view: Box<dyn View> = if mirror.h264 {
            handset.view(mirror.longest).await.map_err(phone_trouble)?
        } else {
            Box::new(Pictures::new(handset, mirror.longest))
        };
        let mut began = None;
        while let Some(frame) = view.next().await {
            let began = *began.get_or_insert(frame.micros);
            let header = tactotum_protocol::mirror::Header {
                kind: match frame.kind {
                    tactotum_device::FrameKind::H264 => tactotum_protocol::mirror::Kind::H264,
                    tactotum_device::FrameKind::Jpeg => tactotum_protocol::mirror::Kind::Jpeg,
                },
                key: frame.key,
                width: u16::try_from(frame.size.width).unwrap_or(u16::MAX),
                height: u16::try_from(frame.size.height).unwrap_or(u16::MAX),
                micros: frame.micros.saturating_sub(began),
                length: u32::try_from(frame.bytes.len()).unwrap_or(u32::MAX),
            };
            let sent = async {
                writing.write_all(&header.to_bytes()).await?;
                writing.write_all(&frame.bytes).await
            };
            if !matches!(tokio::time::timeout(PATIENCE, sent).await, Ok(Ok(()))) {
                break;
            }
        }
        Ok::<(), Failure>(())
    };
    let mut nothing = [0; 64];
    tokio::select! {
        shown = shown => if let Err(failure) = shown { tracing::warn!(%failure, "the screen cannot be shown") },
        // The client says nothing any more, so this only ends when it hangs up.
        () = async { while reading.read(&mut nothing).await.is_ok_and(|count| count > 0) {} } => {}
        () = desk.left() => {}
    }
}
