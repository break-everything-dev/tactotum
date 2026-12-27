//! A made-up ADB server with one made-up phone, on which a made-up helper runs.

use std::sync::{Arc, Mutex};

use serde_json::Value;
use tactotum_adb::{Address, Server};
use tactotum_core::phone::PhoneId;
use tactotum_device::Phones;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

/// What the helper does with a question.
pub enum Reaction {
    /// Answers with this JSON.
    Answer(&'static str),
    /// Answers with this JSON and these bytes.
    Bytes(&'static str, &'static [u8]),
    /// Refuses, with one of the kinds in `docs/helper-protocol.md`.
    Refuse(&'static str),
    /// Tells this news first and then says that it is done.
    Tell(&'static str),
    /// The cable wobbles.
    HangUp,
}

type React = dyn Fn(&str, usize) -> Reaction + Send + Sync;

/// One question that the helper was asked.
#[derive(Debug, Clone)]
pub struct Asked {
    pub what: String,
    pub words: Value,
    pub bytes: Vec<u8>,
}

#[derive(Default)]
pub struct Told {
    pub asked: Vec<Asked>,
    /// Commands for the shell. Other programs could see these.
    pub commands: Vec<String>,
    pub pushed: usize,
    /// The names of the helpers that run.
    pub running: Vec<String>,
}

pub struct Pretend {
    pub phones: Phones,
    pub id: PhoneId,
    pub told: Arc<Mutex<Told>>,
}

impl Pretend {
    /// How often the helper was brought to the phone.
    pub fn pushed(&self) -> usize {
        self.told.lock().unwrap().pushed
    }

    pub fn asked(&self, what: &str) -> Vec<Asked> {
        self.told.lock().unwrap().asked.iter().filter(|asked| asked.what == what).cloned().collect()
    }
}

/// `react` is told what was asked and how often it has been asked before.
pub async fn phone(
    serial: &str,
    running: &[&str],
    react: impl Fn(&str, usize) -> Reaction + Send + Sync + 'static,
) -> Pretend {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = Address::Tcp(listener.local_addr().unwrap().to_string());
    let running = running.iter().map(|name| (*name).to_owned()).collect();
    let told = Arc::new(Mutex::new(Told { running, ..Told::default() }));
    let (shared, react, name): (_, Arc<React>, _) = (Arc::clone(&told), Arc::new(react), serial.to_owned());
    tokio::spawn(async move {
        while let Ok((socket, _)) = listener.accept().await {
            tokio::spawn(serve(socket, name.clone(), Arc::clone(&shared), Arc::clone(&react)));
        }
    });
    let phones = Phones::known_to(Server::at(address)).await;
    Pretend { phones, id: PhoneId(serial.into()), told }
}

async fn request(socket: &mut TcpStream) -> Option<String> {
    let mut digits = [0; 4];
    socket.read_exact(&mut digits).await.ok()?;
    let mut text = vec![0; usize::from_str_radix(std::str::from_utf8(&digits).ok()?, 16).ok()?];
    socket.read_exact(&mut text).await.ok()?;
    String::from_utf8(text).ok()
}

async fn serve(
    mut socket: TcpStream,
    serial: String,
    told: Arc<Mutex<Told>>,
    react: Arc<React>,
) -> Option<()> {
    loop {
        let service = request(&mut socket).await?;
        socket.write_all(b"OKAY").await.ok()?;
        if service == "host:track-devices-l" {
            let list = format!("{serial} device model:Pretend transport_id:1\n");
            socket.write_all(format!("{:04x}{list}", list.len()).as_bytes()).await.ok()?;
            std::future::pending::<()>().await;
        } else if let Some(command) = service.strip_prefix("shell,v2,raw:") {
            return shell(socket, command, &told).await;
        } else if service == "sync:" {
            let mut rest = Vec::new();
            while !rest.ends_with(b"DONE\0\0\0\0") {
                let mut some = [0; 4096];
                let count = socket.read(&mut some).await.ok()?;
                rest.extend(&some[..count]);
            }
            told.lock().unwrap().pushed += 1;
            socket.write_all(b"OKAY\0\0\0\0").await.ok()?;
        } else if let Some(name) = service.strip_prefix("localabstract:") {
            return helper(socket, name, &told, &*react).await;
        }
    }
}

async fn say(socket: &mut TcpStream, kind: u8, bytes: &[u8]) -> Option<()> {
    socket.write_u8(kind).await.ok()?;
    socket.write_u32_le(bytes.len() as u32).await.ok()?;
    socket.write_all(bytes).await.ok()
}

async fn shell(mut socket: TcpStream, command: &str, told: &Mutex<Told>) -> Option<()> {
    told.lock().unwrap().commands.push(command.into());
    if command == "getprop" {
        say(&mut socket, 1, b"[ro.build.version.release]: [16]\n[ro.build.version.sdk]: [36]\n").await?;
    } else if command.contains("/proc/net/unix") {
        let running = told.lock().unwrap().running.join("\n");
        say(&mut socket, 1, running.as_bytes()).await?;
    } else if let Some((_, arguments)) = command.split_once("helper.Main ") {
        let name = arguments.split(' ').next()?.to_owned();
        told.lock().unwrap().running.push(name);
        say(&mut socket, 1, b"ready\n").await?;
        std::future::pending::<()>().await;
    }
    say(&mut socket, 3, &[0]).await
}

async fn helper(mut socket: TcpStream, name: &str, told: &Mutex<Told>, react: &React) -> Option<()> {
    loop {
        let (words, bytes) = (socket.read_u32().await.ok()?, socket.read_u32().await.ok()?);
        let (mut text, mut rest) = (vec![0; words as usize], vec![0; bytes as usize]);
        socket.read_exact(&mut text).await.ok()?;
        socket.read_exact(&mut rest).await.ok()?;
        let words: Value = serde_json::from_slice(&text).ok()?;
        let (id, what) = (words["id"].clone(), words["do"].as_str()?.to_owned());
        let before = {
            let mut told = told.lock().unwrap();
            let before = told.asked.iter().filter(|asked| asked.what == what).count();
            told.asked.push(Asked { what: what.clone(), words, bytes: rest });
            before
        };
        let mut bytes: &[u8] = &[];
        let answer = match what.as_str() {
            "hello" => format!(r#"{{"id":{id},"ok":{{"version":"1","can_touch":true}}}}"#),
            "feels_fingers" => format!(r#"{{"id":{id},"ok":true}}"#),
            "quit" => {
                told.lock().unwrap().running.retain(|running| running != name);
                return None;
            }
            _ => match react(&what, before) {
                Reaction::Answer(json) => format!(r#"{{"id":{id},"ok":{json}}}"#),
                Reaction::Bytes(json, file) => {
                    bytes = file;
                    format!(r#"{{"id":{id},"ok":{json}}}"#)
                }
                Reaction::Refuse(kind) => format!(r#"{{"id":{id},"failed":"{kind}","why":"because"}}"#),
                Reaction::Tell(news) => {
                    let news = format!(r#"{{"news":{news}}}"#);
                    write(&mut socket, &news, &[]).await?;
                    format!(r#"{{"id":{id},"ok":null}}"#)
                }
                Reaction::HangUp => return None,
            },
        };
        write(&mut socket, &answer, bytes).await?;
    }
}

async fn write(socket: &mut TcpStream, words: &str, bytes: &[u8]) -> Option<()> {
    socket.write_u32(words.len() as u32).await.ok()?;
    socket.write_u32(bytes.len() as u32).await.ok()?;
    socket.write_all(words.as_bytes()).await.ok()?;
    socket.write_all(bytes).await.ok()
}
