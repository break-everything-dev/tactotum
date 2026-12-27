//! Talks to a made-up ADB server.
#![allow(missing_docs, clippy::unwrap_used)]

mod fake;

use tactotum_adb::{Error, Stat, State};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[tokio::test]
async fn a_phone_is_followed_from_shy_to_ready_to_gone() {
    let fake = fake::start().await;
    assert_eq!(fake.server.version().await.unwrap(), 41);
    let mut watch = fake.server.watch().await.unwrap();
    assert_eq!(watch.next().await.unwrap()[0].state, State::Unauthorized);
    let ready = &watch.next().await.unwrap()[0];
    assert_eq!((&ready.state, ready.model.as_str()), (&State::Device, "Pixel 9"));
    assert_eq!(watch.next().await.unwrap(), []);
    assert!(watch.next().await.is_err(), "the end of the server is not an empty list");
}

#[tokio::test]
async fn a_command_keeps_words_complaints_and_the_exit_code_apart() {
    let fake = fake::start().await;
    let phone = fake.server.device("SERIAL0001");
    let output = phone.shell("whatever").await.unwrap();
    assert_eq!(output.text(), "some words");
    assert_eq!((output.stderr.as_slice(), output.code), (b"careful!".as_slice(), 7));
}

#[tokio::test]
async fn a_secret_is_read_by_the_command_and_is_not_part_of_it() {
    let fake = fake::start().await;
    fake.server.device("SERIAL0001").shell_with("read secret", b"hush").await.unwrap();
    let told = fake.told.lock().unwrap();
    assert_eq!(told.stdin, b"hush");
    assert!(told.services.iter().all(|service| !service.contains("hush")));
}

#[tokio::test]
async fn a_command_that_was_cut_off_has_not_succeeded() {
    let fake = fake::start().await;
    let error = fake.server.device("SERIAL0001").shell("vanish").await.unwrap_err();
    assert!(matches!(error, Error::Closed), "{error:?}");
}

#[tokio::test]
async fn a_large_file_arrives_whole_and_in_pieces() {
    let fake = fake::start().await;
    let phone = fake.server.device("SERIAL0001");
    let content: Vec<u8> = (0..150_000_u32).map(|number| number as u8).collect();
    phone.push(&content, "/data/local/tmp/thing", 0o644).await.unwrap();
    let (target, arrived, pieces) = fake.told.lock().unwrap().files[0].clone();
    assert_eq!(target, "/data/local/tmp/thing,33188");
    assert_eq!((arrived == content, pieces), (true, 3));

    let error = phone.push(b"x", "/full/thing", 0o644).await.unwrap_err();
    assert_eq!(error.to_string(), "no room");
}

#[tokio::test]
async fn a_missing_file_is_told_from_one_that_is_there() {
    let fake = fake::start().await;
    let phone = fake.server.device("SERIAL0001");
    assert_eq!(phone.stat("/there").await.unwrap(), Some(Stat { mode: 0o100_644, size: 5, changed: 9 }));
    assert_eq!(phone.stat("/missing").await.unwrap(), None);
}

#[tokio::test]
async fn a_socket_on_the_phone_carries_bytes_both_ways() {
    let fake = fake::start().await;
    let phone = fake.server.device("SERIAL0001");
    let mut socket = phone.socket("echo").await.unwrap();
    socket.write_all(b"\0\xffhello").await.unwrap();
    let mut back = [0; 7];
    socket.read_exact(&mut back).await.unwrap();
    assert_eq!(&back, b"\0\xffhello");
    assert!(matches!(phone.socket("nobody").await.unwrap_err(), Error::Closed));
}

#[tokio::test]
async fn it_is_clear_why_a_phone_cannot_be_used() {
    let fake = fake::start().await;
    assert!(matches!(fake.server.device("GONE").shell("x").await.unwrap_err(), Error::NotConnected));
    assert!(matches!(fake.server.device("SHY").shell("x").await.unwrap_err(), Error::NotAllowed));
}

#[tokio::test]
async fn pairing_and_connecting_say_what_became_of_them() {
    let fake = fake::start().await;
    fake.server.pair("192.0.2.7:37215", "123456").await.unwrap();
    let error = fake.server.connect("192.0.2.7:5555").await.unwrap_err();
    assert!(error.to_string().contains("Connection refused"), "{error}");
}

#[tokio::test]
#[ignore = "needs an ADB server"]
async fn the_real_server_answers() {
    let server = tactotum_adb::Server::open().await.unwrap();
    println!("version {}, phones {:?}", server.version().await.unwrap(), server.list().await.unwrap());
    println!("nearby {:?}", server.nearby().await);
}

#[tokio::test]
async fn a_phone_that_has_dropped_out_is_waited_for() {
    let fake = fake::start().await;
    let soon = std::time::Duration::from_millis(200);
    assert!(fake.server.device("SERIAL0001").wait(soon).await, "it is there after the owner has said yes");
    assert!(!fake.server.device("SERIAL0002").wait(soon).await);
}
