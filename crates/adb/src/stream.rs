//! One connection to the server, and the few words that are said on it.

use std::{
    io,
    pin::Pin,
    task::{Context, Poll},
};

use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf},
    net::{TcpStream, UnixStream},
};

use crate::{Address, Error};

/// The longest text that we accept from the server.
const LONGEST: usize = 0xffff;

/// A connection. Once it has been handed to a service of the phone, whatever is written arrives there.
#[derive(Debug)]
pub struct Stream(Socket);

#[derive(Debug)]
enum Socket {
    Tcp(TcpStream),
    Unix(UnixStream),
}

impl Stream {
    pub(crate) async fn connect(to: &Address) -> io::Result<Self> {
        Ok(Self(match to {
            Address::Tcp(address) => {
                let socket = TcpStream::connect(address).await?;
                socket.set_nodelay(true)?; // We send small things and wait for the answer.
                Socket::Tcp(socket)
            }
            Address::Unix(path) => Socket::Unix(UnixStream::connect(path).await?),
        }))
    }

    /// Asks for a service and waits until it has been granted.
    pub(crate) async fn ask(&mut self, service: &str) -> Result<(), Error> {
        if service.len() > LONGEST {
            return Err(Error::Refused("the command is too long".into()));
        }
        self.write_all(format!("{:04x}{service}", service.len()).as_bytes()).await?;
        self.granted().await
    }

    pub(crate) async fn granted(&mut self) -> Result<(), Error> {
        let mut answer = [0; 4];
        self.read_exact(&mut answer).await.map_err(closed_early)?;
        match &answer {
            b"OKAY" => Ok(()),
            b"FAIL" => Err(Error::from_reason(self.text().await?)),
            other => Err(Error::Nonsense(String::from_utf8_lossy(other).escape_debug().to_string())),
        }
    }

    /// Reads a text that has its length before it, as four hexadecimal digits.
    pub(crate) async fn text(&mut self) -> Result<String, Error> {
        let mut digits = [0; 4];
        self.read_exact(&mut digits).await.map_err(closed_early)?;
        let length = std::str::from_utf8(&digits)
            .ok()
            .and_then(|digits| usize::from_str_radix(digits, 16).ok())
            .ok_or_else(|| Error::Nonsense(String::from_utf8_lossy(&digits).escape_debug().to_string()))?;
        let mut text = vec![0; length];
        self.read_exact(&mut text).await.map_err(closed_early)?;
        Ok(String::from_utf8_lossy(&text).into_owned())
    }
}

fn closed_early(error: io::Error) -> Error {
    if error.kind() == io::ErrorKind::UnexpectedEof { Error::Closed } else { Error::Io(error) }
}

impl AsyncRead for Stream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match &mut self.0 {
            Socket::Tcp(socket) => Pin::new(socket).poll_read(cx, buf),
            Socket::Unix(socket) => Pin::new(socket).poll_read(cx, buf),
        }
    }
}

impl AsyncWrite for Stream {
    fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        match &mut self.0 {
            Socket::Tcp(socket) => Pin::new(socket).poll_write(cx, buf),
            Socket::Unix(socket) => Pin::new(socket).poll_write(cx, buf),
        }
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match &mut self.0 {
            Socket::Tcp(socket) => Pin::new(socket).poll_flush(cx),
            Socket::Unix(socket) => Pin::new(socket).poll_flush(cx),
        }
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match &mut self.0 {
            Socket::Tcp(socket) => Pin::new(socket).poll_shutdown(cx),
            Socket::Unix(socket) => Pin::new(socket).poll_shutdown(cx),
        }
    }
}
