//! The phone as it is now.

use std::io::{self, BufReader, Read as _};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use tactotum_core::phone::PhoneId;
use tactotum_protocol::mirror::{HEADER, Header, Kind};
use tactotum_protocol::{Failure, Request, address};

use super::decode::{Decoder, available};
use super::{Content, Picture};
use crate::client::open_for_frames;

/// No frame is as long as that. Whoever says so has lost their place.
const LONGEST: u32 = 32 << 20;

/// What becomes of watching a phone.
#[derive(Debug)]
pub enum Seen {
    /// The newest picture.
    Picture(Picture),
    /// There will be no more. If something went wrong, this is it.
    Over(Option<Failure>),
}

/// Watches a phone for as long as it exists.
#[derive(Debug)]
pub struct Live {
    line: Arc<Mutex<Line>>,
}

#[derive(Debug, Default)]
struct Line {
    stream: Option<UnixStream>,
    hung_up: bool,
}

impl Live {
    /// Begins to watch. `show` hears of every picture, on another thread.
    pub fn watch(phone: PhoneId, longest: u32, show: impl Fn(Seen) + Send + 'static) -> Self {
        let line = Arc::new(Mutex::new(Line::default()));
        let shared = Arc::clone(&line);
        thread::spawn(move || {
            let request = Request::Mirror { phone, longest, h264: available() };
            let over = match open_for_frames(&address(), request) {
                Ok(reader) => follow(reader, &shared, &show),
                Err(why) => Some(why),
            };
            show(Seen::Over(over));
        });
        Self { line }
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        let mut line = self.line.lock().unwrap_or_else(PoisonError::into_inner);
        line.hung_up = true;
        if let Some(stream) = line.stream.take() {
            // The thread sleeps until something comes in. This wakes it, and it goes.
            let _ = stream.shutdown(Shutdown::Both);
        }
    }
}

fn follow(mut reader: BufReader<UnixStream>, line: &Mutex<Line>, show: &impl Fn(Seen)) -> Option<Failure> {
    {
        let mut line = line.lock().unwrap_or_else(PoisonError::into_inner);
        if line.hung_up {
            return None;
        }
        line.stream = reader.get_ref().try_clone().ok();
    }
    let mut decoder = None;
    loop {
        let (header, bytes) = match read(&mut reader) {
            Ok(frame) => frame,
            // The other side has hung up, or we have.
            Err(why) if why.kind() == io::ErrorKind::UnexpectedEof => return None,
            Err(why) => {
                let what = format!("The picture of the phone broke off: {why}.");
                return Some(Failure { what, hint: None });
            }
        };
        let picture = match header.kind {
            Kind::Jpeg => Some(Picture {
                width: header.width.into(),
                height: header.height.into(),
                content: Content::File(bytes),
            }),
            Kind::H264 => {
                if decoder.is_none() {
                    decoder = Decoder::new();
                }
                decoder.as_mut().and_then(|decoder| decoder.decode(&bytes))
            }
        };
        if let Some(picture) = picture {
            show(Seen::Picture(picture));
        }
    }
}

fn read(reader: &mut BufReader<UnixStream>) -> io::Result<(Header, Vec<u8>)> {
    let mut header = [0; HEADER];
    reader.read_exact(&mut header)?;
    let header = Header::from_bytes(&header).filter(|header| header.length <= LONGEST);
    let header = header.ok_or_else(|| io::Error::other("it is not in a form that we know"))?;
    let mut bytes = vec![0; header.length as usize];
    reader.read_exact(&mut bytes)?;
    Ok((header, bytes))
}
