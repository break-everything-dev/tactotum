//! Commands on the phone, with stdout, stderr and the exit code kept apart ("shell protocol, version 2").

use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::{Error, Stream};

const STDIN: u8 = 0;
const STDOUT: u8 = 1;
const STDERR: u8 = 2;
const EXIT: u8 = 3;
const CLOSE_STDIN: u8 = 4;

/// The phone never sends more than this at once.
const LARGEST: usize = 1 << 20;

/// What a command has said.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Output {
    /// What it said.
    pub stdout: Vec<u8>,
    /// What it complained about.
    pub stderr: Vec<u8>,
    /// Zero if it is content.
    pub code: u8,
}

impl Output {
    /// What it said, as text without blanks around it.
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.stdout).trim().to_owned()
    }
}

/// Something that a running command does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Said {
    /// It says something.
    Out(Vec<u8>),
    /// It complains.
    Err(Vec<u8>),
    /// It has ended with this code.
    Exit(u8),
}

/// A running command. It is hung up on when this is dropped.
#[derive(Debug)]
pub struct Process {
    stream: Stream,
}

impl Process {
    pub(crate) const fn new(stream: Stream) -> Self {
        Self { stream }
    }

    /// Gives it something to read.
    pub async fn write(&mut self, bytes: &[u8]) -> Result<(), Error> {
        for chunk in bytes.chunks(32 * 1024) {
            self.packet(STDIN, chunk).await?;
        }
        Ok(())
    }

    /// Tells it that there is nothing more to read.
    pub async fn close_input(&mut self) -> Result<(), Error> {
        self.packet(CLOSE_STDIN, &[]).await
    }

    async fn packet(&mut self, kind: u8, bytes: &[u8]) -> Result<(), Error> {
        let mut head = [kind, 0, 0, 0, 0];
        head[1..].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
        self.stream.write_all(&head).await?;
        self.stream.write_all(bytes).await?;
        Ok(())
    }

    /// Waits for what it does next. Fails with [`Error::Closed`] if the connection is lost before it has ended.
    pub async fn next(&mut self) -> Result<Said, Error> {
        loop {
            let mut head = [0; 5];
            if self.stream.read_exact(&mut head).await.is_err() {
                return Err(Error::Closed);
            }
            let length = u32::from_le_bytes([head[1], head[2], head[3], head[4]]) as usize;
            if length > LARGEST {
                return Err(Error::Nonsense(format!("a packet of {length} bytes")));
            }
            let mut bytes = vec![0; length];
            self.stream.read_exact(&mut bytes).await?;
            match head[0] {
                STDOUT => return Ok(Said::Out(bytes)),
                STDERR => return Ok(Said::Err(bytes)),
                EXIT => return Ok(Said::Exit(bytes.first().copied().unwrap_or_default())),
                _ => {} // Nothing that concerns us, and newer phones may have more to say.
            }
        }
    }

    /// Waits for its end and collects what it has said.
    pub async fn output(mut self) -> Result<Output, Error> {
        let mut output = Output::default();
        loop {
            match self.next().await? {
                Said::Out(bytes) => output.stdout.extend(bytes),
                Said::Err(bytes) => output.stderr.extend(bytes),
                Said::Exit(code) => return Ok(Output { code, ..output }),
            }
        }
    }
}
