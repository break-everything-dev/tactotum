//! A small web server that answers as it was told to, and remembers what it was asked.

use std::sync::{Arc, Mutex};

use serde_json::Value;
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::{TcpListener, TcpStream},
};

/// What somebody has asked.
#[derive(Debug, Clone)]
pub struct Asked {
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: Value,
}

impl Asked {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(known, _)| known == name).map(|(_, value)| value.as_str())
    }
}

/// What it says to that.
pub struct Reply {
    pub status: u16,
    pub headers: Vec<(&'static str, String)>,
    pub body: String,
}

impl Reply {
    pub fn ok(body: &Value) -> Self {
        Self { status: 200, headers: Vec::new(), body: body.to_string() }
    }

    pub fn error(status: u16, body: &Value) -> Self {
        Self { status, ..Self::ok(body) }
    }
}

type Mind = Arc<dyn Fn(usize, &Asked) -> Reply + Send + Sync>;

#[derive(Clone, Default)]
struct Notes {
    asked: Arc<Mutex<Vec<Asked>>>,
    connections: Arc<Mutex<usize>>,
}

pub struct Server {
    pub address: String,
    notes: Notes,
}

impl Server {
    /// Answers with what the function says. It is told how many questions came before.
    pub async fn start(mind: impl Fn(usize, &Asked) -> Reply + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let notes = Notes::default();
        let (mind, kept): (Mind, Notes) = (Arc::new(mind), notes.clone());
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                *notes.connections.lock().unwrap() += 1;
                tokio::spawn(serve(stream, Arc::clone(&mind), notes.clone()));
            }
        });
        Self { address, notes: kept }
    }

    pub fn asked(&self) -> Vec<Asked> {
        self.notes.asked.lock().unwrap().clone()
    }

    pub fn connections(&self) -> usize {
        *self.notes.connections.lock().unwrap()
    }
}

async fn serve(stream: TcpStream, mind: Mind, notes: Notes) -> Option<()> {
    let mut stream = BufReader::new(stream);
    loop {
        let mut first = String::new();
        if stream.read_line(&mut first).await.ok()? == 0 {
            return None;
        }
        let path = first.split(' ').nth(1)?.to_owned();
        let mut headers = Vec::new();
        loop {
            let mut line = String::new();
            stream.read_line(&mut line).await.ok()?;
            let Some((name, value)) = line.trim().split_once(':') else { break };
            headers.push((name.to_lowercase(), value.trim().to_owned()));
        }
        let length = headers.iter().find(|(name, _)| name == "content-length");
        let mut body = vec![0; length.map_or(0, |(_, length)| length.parse().unwrap())];
        stream.read_exact(&mut body).await.ok()?;
        let asked = Asked { path, headers, body: serde_json::from_slice(&body).unwrap_or_default() };
        let before = {
            let mut all = notes.asked.lock().unwrap();
            all.push(asked.clone());
            all.len() - 1
        };
        let reply = mind(before, &asked);
        let more: Vec<String> =
            reply.headers.iter().map(|(name, value)| format!("{name}: {value}\r\n")).collect();
        let head = format!(
            "HTTP/1.1 {} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\n{}\r\n",
            reply.status,
            reply.body.len(),
            more.concat()
        );
        stream.write_all(head.as_bytes()).await.ok()?;
        stream.write_all(reply.body.as_bytes()).await.ok()?;
    }
}
