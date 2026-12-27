//! A made-up ADB server with one made-up phone, `SERIAL0001`.

use std::sync::{Arc, Mutex};

use tactotum_adb::{Address, Server};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

/// What the made-up phone has been told.
#[derive(Debug, Default)]
pub struct Told {
    pub services: Vec<String>,
    pub stdin: Vec<u8>,
    pub files: Vec<(String, Vec<u8>, usize)>,
}

pub struct Fake {
    pub server: Server,
    pub told: Arc<Mutex<Told>>,
}

pub async fn start() -> Fake {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let server = Server::at(Address::Tcp(listener.local_addr().unwrap().to_string()));
    let told = Arc::new(Mutex::new(Told::default()));
    let shared = Arc::clone(&told);
    tokio::spawn(async move {
        while let Ok((socket, _)) = listener.accept().await {
            tokio::spawn(serve(socket, Arc::clone(&shared)));
        }
    });
    Fake { server, told }
}

async fn request(socket: &mut TcpStream) -> Option<String> {
    let mut digits = [0; 4];
    socket.read_exact(&mut digits).await.ok()?;
    let length = usize::from_str_radix(std::str::from_utf8(&digits).ok()?, 16).ok()?;
    let mut text = vec![0; length];
    socket.read_exact(&mut text).await.ok()?;
    String::from_utf8(text).ok()
}

async fn text(socket: &mut TcpStream, text: &str) {
    socket.write_all(format!("{:04x}{text}", text.len()).as_bytes()).await.unwrap();
}

async fn fail(socket: &mut TcpStream, reason: &str) {
    socket.write_all(b"FAIL").await.unwrap();
    text(socket, reason).await;
}

async fn serve(mut socket: TcpStream, told: Arc<Mutex<Told>>) {
    while let Some(service) = request(&mut socket).await {
        told.lock().unwrap().services.push(service.clone());
        match service.as_str() {
            "host:version" => {
                socket.write_all(b"OKAY").await.unwrap();
                return text(&mut socket, "0029").await;
            }
            "host:track-devices-l" => {
                socket.write_all(b"OKAY").await.unwrap();
                text(&mut socket, "SERIAL0001 unauthorized usb:1-4 transport_id:1\n").await;
                text(&mut socket, "SERIAL0001 device usb:1-4 model:Pixel_9 transport_id:1\n").await;
                return text(&mut socket, "").await;
            }
            "host:transport:SERIAL0001" => socket.write_all(b"OKAY").await.unwrap(),
            "host:transport:SHY" => {
                return fail(&mut socket, "device unauthorized.\nThis adb server's …").await;
            }
            "host:connect:192.0.2.7:5555" => {
                socket.write_all(b"OKAY").await.unwrap();
                return text(&mut socket, "failed to connect to '192.0.2.7:5555': Connection refused").await;
            }
            "host:pair:123456:192.0.2.7:37215" => {
                socket.write_all(b"OKAY").await.unwrap();
                return text(&mut socket, "Successfully paired to 192.0.2.7:37215 [guid=adb-X]").await;
            }
            "localabstract:echo" => {
                socket.write_all(b"OKAY").await.unwrap();
                let (mut from, mut to) = socket.split();
                tokio::io::copy(&mut from, &mut to).await.unwrap();
                return;
            }
            "sync:" => {
                socket.write_all(b"OKAY").await.unwrap();
                return sync(socket, told).await;
            }
            other if other.starts_with("shell,v2,raw:") => {
                socket.write_all(b"OKAY").await.unwrap();
                return shell(socket, &other["shell,v2,raw:".len()..], told).await;
            }
            other if other.starts_with("host:transport:") => {
                return fail(&mut socket, "device 'whatever' not found").await;
            }
            _ => return fail(&mut socket, "closed").await,
        }
    }
}

async fn packet(socket: &mut TcpStream, kind: u8, bytes: &[u8]) {
    let mut whole = vec![kind];
    whole.extend((bytes.len() as u32).to_le_bytes());
    whole.extend(bytes);
    // In two parts, as a network does it.
    let (first, second) = whole.split_at(whole.len() / 2);
    socket.write_all(first).await.unwrap();
    tokio::task::yield_now().await;
    socket.write_all(second).await.unwrap();
}

async fn shell(mut socket: TcpStream, command: &str, told: Arc<Mutex<Told>>) {
    loop {
        let (kind, length) = (socket.read_u8().await.unwrap(), socket.read_u32_le().await.unwrap());
        let mut bytes = vec![0; length as usize];
        socket.read_exact(&mut bytes).await.unwrap();
        match kind {
            0 => told.lock().unwrap().stdin.extend(bytes),
            4 => break,
            other => panic!("a packet of kind {other}"),
        }
    }
    packet(&mut socket, 1, b"some ").await;
    packet(&mut socket, 2, b"careful!").await;
    packet(&mut socket, 9, b"from the future").await;
    packet(&mut socket, 1, b"words\n").await;
    if command != "vanish" {
        packet(&mut socket, 3, &[7]).await;
    }
}

async fn sync(mut socket: TcpStream, told: Arc<Mutex<Told>>) {
    let (mut target, mut content, mut pieces) = (String::new(), Vec::new(), 0);
    loop {
        let mut word = [0; 4];
        socket.read_exact(&mut word).await.unwrap();
        let number = socket.read_u32_le().await.unwrap();
        let mut bytes = vec![0; if &word == b"DONE" { 0 } else { number as usize }];
        socket.read_exact(&mut bytes).await.unwrap();
        match &word {
            b"SEND" => target = String::from_utf8(bytes).unwrap(),
            b"DATA" => {
                content.extend(bytes);
                pieces += 1;
            }
            b"DONE" if target.starts_with("/full/") => {
                socket.write_all(b"FAIL\x07\x00\x00\x00no room").await.unwrap();
                return;
            }
            b"DONE" => {
                told.lock().unwrap().files.push((target, content, pieces));
                socket.write_all(b"OKAY\0\0\0\0").await.unwrap();
                return;
            }
            b"STAT" => {
                let numbers = if bytes == b"/there" { [0o100_644_u32, 5, 9] } else { [0; 3] };
                socket.write_all(b"STAT").await.unwrap();
                for number in numbers {
                    socket.write_u32_le(number).await.unwrap();
                }
                return;
            }
            other => panic!("{other:?}"),
        }
    }
}
