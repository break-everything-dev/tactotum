//! Files on the phone ("sync protocol").

use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::{Error, Stream};

/// The most that fits into one piece.
const PIECE: usize = 64 * 1024;

/// What is known about a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stat {
    /// Kind and permissions, as `stat` has them.
    pub mode: u32,
    /// Its size in bytes.
    pub size: u32,
    /// When it was changed, in seconds since 1970.
    pub changed: u32,
}

fn head(word: [u8; 4], number: u32) -> [u8; 8] {
    let mut head = [0; 8];
    head[..4].copy_from_slice(&word);
    head[4..].copy_from_slice(&number.to_le_bytes());
    head
}

pub(crate) async fn push(mut stream: Stream, bytes: &[u8], path: &str, mode: u32) -> Result<(), Error> {
    let target = format!("{path},{}", 0o100_000 | mode);
    stream.write_all(&head(*b"SEND", target.len() as u32)).await?;
    stream.write_all(target.as_bytes()).await?;
    for piece in bytes.chunks(PIECE) {
        stream.write_all(&head(*b"DATA", piece.len() as u32)).await?;
        stream.write_all(piece).await?;
    }
    stream.write_all(&head(*b"DONE", 0)).await?;

    let mut answer = [0; 8];
    stream.read_exact(&mut answer).await?;
    let (word, length) = answer.split_at(4);
    if word == b"OKAY" {
        return Ok(());
    }
    let length = length.iter().rev().fold(0, |number, byte| number << 8 | usize::from(*byte));
    let mut reason = vec![0; length.min(PIECE)];
    stream.read_exact(&mut reason).await?;
    Err(Error::Refused(String::from_utf8_lossy(&reason).into_owned()))
}

pub(crate) async fn stat(mut stream: Stream, path: &str) -> Result<Option<Stat>, Error> {
    stream.write_all(&head(*b"STAT", path.len() as u32)).await?;
    stream.write_all(path.as_bytes()).await?;
    let mut word = [0; 4];
    stream.read_exact(&mut word).await?;
    if &word != b"STAT" {
        return Err(Error::Nonsense(String::from_utf8_lossy(&word).escape_debug().to_string()));
    }
    let stat = Stat {
        mode: stream.read_u32_le().await?,
        size: stream.read_u32_le().await?,
        changed: stream.read_u32_le().await?,
    };
    Ok((stat.mode != 0).then_some(stat))
}
