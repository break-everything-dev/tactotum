//! Speaks with scrcpy's server, which encodes the phone's screen and sound. See `assets/scrcpy/README.md`.

use std::{
    fs::File,
    io::{self, Read as _},
    time::Duration,
};

use tactotum_adb::{Device, Error, Process, Said, Stream};
use tactotum_core::screen::Size;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    task::AbortHandle,
    time::{Instant, timeout},
};

const VERSION: &str = "5.2";

static PROGRAM: &[u8] = include_bytes!("../assets/scrcpy/scrcpy-server");

/// How long it may take to listen. A phone needs half a second, an emulator without help many.
const PATIENCE: Duration = Duration::from_secs(40);

/// No packet is larger.
const LARGEST: u32 = 32 << 20;

const H264: u32 = u32::from_be_bytes(*b"h264");
const AAC: u32 = u32::from_be_bytes(*b"\0aac");

const SESSION: u64 = 1 << 63;
const CONFIG: u64 = 1 << 62;
const KEY: u64 = 1 << 61;

/// What we want from it. Each is a program of its own on the phone, so that none has to wait for another.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Want {
    /// The screen, with its longer side no longer than this.
    Pictures { longest: u32 },
    /// The sound.
    Sound,
    /// Only to give orders.
    Orders,
}

/// A running server.
#[derive(Debug)]
pub(crate) struct Scrcpy {
    /// It ends when this is dropped, and puts the phone back as it was.
    _running: Running,
    /// Pictures or sound.
    media: Option<Stream>,
    /// The stream has been introduced.
    introduced: bool,
    orders: Option<Stream>,
}

/// Hangs up on the program when it is dropped.
#[derive(Debug)]
struct Running(AbortHandle);

impl Drop for Running {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// What comes from the phone.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Packet {
    /// From now on, pictures have this size, and a new series begins.
    Size(Size),
    /// What a decoder has to know first.
    Config(Vec<u8>),
    /// A frame, or a piece of sound.
    Media { micros: u64, key: bool, bytes: Vec<u8> },
}

impl Scrcpy {
    pub(crate) async fn start(device: &Device, want: Want) -> Result<Self, Error> {
        let mut random = [0; 4];
        File::open("/dev/urandom").and_then(|mut source| source.read_exact(&mut random))?;
        let id = u32::from_be_bytes(random) & 0x7fff_ffff;
        let path = format!("/data/local/tmp/tactotum-scrcpy-{id:08x}.jar");
        device.push(PROGRAM, &path, 0o644).await?;
        let (video, audio, control) = match want {
            Want::Pictures { .. } => (true, false, true),
            Want::Sound => (false, true, false),
            Want::Orders => (false, false, true),
        };
        let mut command = format!(
            "CLASSPATH={path} exec app_process / com.genymobile.scrcpy.Server {VERSION} scid={id:08x} \
             log_level=warn tunnel_forward=true send_device_meta=false video={video} audio={audio} \
             control={control} clipboard_autosync=false power_on=false cleanup=true"
        );
        if let Want::Pictures { longest } = want {
            // Whoever joins or jumps has to begin with a frame that stands alone, so there are many of them.
            command +=
                " video_codec=h264 video_codec_options=i-frame-interval=2 max_fps=30 video_bit_rate=4000000";
            command += " max_size=";
            command += &longest.to_string();
        }
        if audio {
            // The other source is there on more phones, but they fall silent while they are being recorded.
            command += " audio_source=playback audio_dup=true audio_codec=aac audio_bit_rate=96000";
        }
        let mut process = device.spawn(&command).await?;
        let name = format!("scrcpy_{id:08x}");
        let mut first = listen_for(device, &name, &mut process).await?;
        let (media, orders) = if video {
            (Some(first), Some(device.socket(&name).await?))
        } else if audio {
            (Some(first), None)
        } else {
            first.flush().await?;
            (None, Some(first))
        };
        Ok(Self {
            _running: Running(tokio::spawn(follow(process)).abort_handle()),
            media,
            introduced: false,
            orders,
        })
    }

    /// Waits for the next packet. Must not be dropped before it returns if it is to be called again.
    pub(crate) async fn next(&mut self) -> Result<Packet, Error> {
        let stream = self.media.as_mut().ok_or(Error::Closed)?;
        if !self.introduced {
            match stream.read_u32().await? {
                H264 | AAC => self.introduced = true,
                0 | 1 => return Err(Error::Refused("the phone cannot encode this".into())),
                other => return Err(Error::Nonsense(format!("codec {other:08x}"))),
            }
        }
        let head = stream.read_u64().await?;
        let last = stream.read_u32().await?;
        if head & SESSION != 0 {
            let width = (head & 0xffff_ffff) as i32;
            return Ok(Packet::Size(Size { width, height: last.cast_signed() }));
        }
        if last > LARGEST {
            return Err(Error::Nonsense(format!("a packet of {last} bytes")));
        }
        let mut bytes = vec![0; last as usize];
        stream.read_exact(&mut bytes).await?;
        if head & CONFIG != 0 {
            return Ok(Packet::Config(bytes));
        }
        Ok(Packet::Media { micros: head & !(SESSION | CONFIG | KEY), key: head & KEY != 0, bytes })
    }

    /// Gives up the pictures and keeps the way to give orders, so that both can be used at the same time.
    pub(crate) fn orders(&mut self) -> Option<Orders> {
        self.orders.take().map(Orders)
    }
}

/// The way to give orders.
#[derive(Debug)]
pub(crate) struct Orders(Stream);

impl Orders {
    /// Turns the phone's own panel off or on. Everything else goes on.
    pub(crate) async fn light(&mut self, on: bool) -> io::Result<()> {
        self.0.write_all(&[10, u8::from(on)]).await
    }

    /// Asks for a new series of pictures, which begins with one that can be shown alone.
    pub(crate) async fn begin_anew(&mut self) -> io::Result<()> {
        self.0.write_all(&[17]).await
    }
}

/// Connects as soon as somebody listens. The first byte tells that it is really the program and not only ADB, which
/// says yes before it knows.
async fn listen_for(device: &Device, name: &str, process: &mut Process) -> Result<Stream, Error> {
    let connected = async {
        let begun = Instant::now();
        loop {
            if let Ok(mut stream) = device.socket(name).await {
                stream.read_u8().await?;
                return Ok(stream);
            }
            // The program does not say when it is ready. At first it is worth asking often.
            let pause = if begun.elapsed() < Duration::from_secs(3) { 25 } else { 200 };
            tokio::time::sleep(Duration::from_millis(pause)).await;
        }
    };
    tokio::select! {
        stream = timeout(PATIENCE, connected) => stream.map_err(|_| Error::TooSlow("starting the picture"))?,
        () = listen(process) => Err(Error::Refused("the program for the picture has ended at once".into())),
    }
}

/// Passes on what the program says about itself, until it ends.
async fn listen(process: &mut Process) {
    while let Ok(Said::Out(bytes) | Said::Err(bytes)) = process.next().await {
        tracing::debug!(target: "scrcpy", "{}", String::from_utf8_lossy(&bytes).trim().escape_debug());
    }
}

async fn follow(mut process: Process) {
    listen(&mut process).await;
}
