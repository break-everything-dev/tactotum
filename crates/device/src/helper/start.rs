//! Finding a helper that runs already, or bringing one to the phone and starting it.

use std::{
    fs::File,
    hash::{DefaultHasher, Hash, Hasher},
    io::Read as _,
    time::Duration,
};

use tactotum_adb::{Device, Error, Process, Said, Stream};
use tactotum_core::ports::PhoneError;
use tokio::time::timeout;

use super::{lost, wire};

/// The program. `helper/build.sh` makes it.
static PROGRAM: &[u8] = include_bytes!("../../assets/tactotum-helper.jar");

const FOLDER: &str = "/data/local/tmp";

/// A phone needs less than a second. An emulator without help from the processor needs many.
const PATIENCE: Duration = Duration::from_secs(40);

/// What names this very program, so that two versions of Tactotum do not talk past each other.
fn version() -> String {
    let mut hasher = DefaultHasher::new();
    PROGRAM.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// A name that nobody can guess, for the socket and for the file.
fn new_name(version: &str) -> Result<String, PhoneError> {
    let mut random = [0_u8; 16];
    File::open("/dev/urandom")
        .and_then(|mut source| source.read_exact(&mut random))
        .map_err(|error| PhoneError::Other(format!("this computer has no random numbers: {error}")))?;
    Ok(format!("tactotum-{version}-{:032x}", u128::from_be_bytes(random)))
}

/// Connects to the helper on a phone. Only one can run at a time, because Android has only one place for it.
pub(super) async fn reach(device: &Device) -> Result<Stream, PhoneError> {
    let version = version();
    for name in running(device).await? {
        if let Ok(stream) = device.socket(&name).await {
            if name.starts_with(&format!("tactotum-{version}-")) {
                return Ok(stream);
            }
            send_away(stream).await;
        }
    }
    let name = new_name(&version)?;
    let path = format!("{FOLDER}/{name}.jar");
    device.push(PROGRAM, &path, 0o644).await.map_err(understand)?;
    // Without the trap it would be ended together with this shell when the cable wobbles.
    let command =
        format!("trap '' HUP; CLASSPATH={path} exec app_process / dev.tactotum.helper.Main {name} {version}");
    let mut process = device.spawn(&command).await.map_err(understand)?;
    let ready = timeout(PATIENCE, until_ready(&mut process)).await;
    match ready {
        Ok(Ok(())) => {}
        Ok(Err(why)) => {
            let _ = device.shell(&format!("rm -f {path}")).await;
            return Err(PhoneError::Other(format!("the helper on the phone did not start: {why}")));
        }
        Err(_) => return Err(lost("the helper on the phone took too long to start")),
    }
    tokio::spawn(follow(process));
    device.socket(&name).await.map_err(understand)
}

/// The names of helpers that run on the phone.
async fn running(device: &Device) -> Result<Vec<String>, PhoneError> {
    let command = "grep -ao 'tactotum-[0-9a-f]*-[0-9a-f]*' /proc/net/unix | sort -u";
    let output = device.shell(command).await.map_err(understand)?;
    Ok(output.text().lines().map(str::to_owned).collect())
}

/// Ends a helper of another version, which would be in the way.
async fn send_away(mut stream: Stream) {
    let gone = async {
        wire::write(&mut stream, br#"{"id":1,"do":"quit"}"#, &[]).await?;
        while wire::read(&mut stream).await.is_ok() {}
        std::io::Result::Ok(())
    };
    if timeout(Duration::from_secs(5), gone).await.is_err() {
        tracing::warn!("an old helper does not want to go");
    }
}

/// Waits until the helper says that it is ready. Otherwise tells what it said instead.
async fn until_ready(process: &mut Process) -> Result<(), String> {
    let mut said = Vec::new();
    loop {
        match process.next().await {
            Ok(Said::Out(bytes) | Said::Err(bytes)) => {
                said.extend(bytes);
                if said.split(|byte| *byte == b'\n').any(|line| line == b"ready") {
                    return Ok(());
                }
            }
            Ok(Said::Exit(_)) | Err(_) => return Err(first_lines(&said)),
        }
    }
}

fn first_lines(said: &[u8]) -> String {
    let text = String::from_utf8_lossy(said);
    let lines: Vec<String> =
        text.lines().take(3).map(|line| line.trim().escape_debug().to_string()).collect();
    if lines.is_empty() { "it said nothing".to_owned() } else { lines.join(" / ") }
}

/// Listens to what the helper says about itself, for as long as it runs.
async fn follow(mut process: Process) {
    while let Ok(said) = process.next().await {
        match said {
            Said::Out(bytes) | Said::Err(bytes) => {
                for line in String::from_utf8_lossy(&bytes).lines() {
                    tracing::debug!(target: "helper", "{}", line.escape_debug());
                }
            }
            Said::Exit(code) => {
                tracing::debug!(code, "the helper has ended");
                return;
            }
        }
    }
}

pub(crate) fn understand(error: Error) -> PhoneError {
    match error {
        Error::NotConnected | Error::NotAllowed | Error::Offline | Error::Closed | Error::Io(_) => {
            lost(error)
        }
        other => PhoneError::Other(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_helper_has_a_name_of_its_own_that_tells_its_version() {
        let version = version();
        let (one, other) = (new_name(&version).unwrap(), new_name(&version).unwrap());
        assert_ne!(one, other);
        assert!(one.starts_with(&format!("tactotum-{version}-")));
        assert_eq!(one.len(), "tactotum-".len() + 16 + 1 + 32);
    }

    #[test]
    fn what_the_phone_complains_about_is_told_without_control_characters() {
        assert_eq!(first_lines(b"\x1b[31mAborted\nwhy\n\n\n\n"), "\\u{1b}[31mAborted / why / ");
        assert_eq!(first_lines(b""), "it said nothing");
    }
}
