//! One phone.

use std::time::Duration;

use tokio::time::timeout;

use crate::{Error, Output, Process, Server, Stat, State, Stream, sync};

/// How long the phone may take to grant a service. Over a sleepy Wi-Fi this is more than one would think.
const PATIENCE: Duration = Duration::from_secs(10);

/// One phone, by its serial number. Costs nothing and says nothing about whether it is there.
#[derive(Debug, Clone)]
pub struct Device {
    server: Server,
    serial: String,
}

impl Device {
    pub(crate) const fn new(server: Server, serial: String) -> Self {
        Self { server, serial }
    }

    /// Its serial number, or its address.
    pub fn serial(&self) -> &str {
        &self.serial
    }

    /// Waits until the phone is there and can be used, but no longer than `limit`. Says whether it is.
    pub async fn wait(&self, limit: Duration) -> bool {
        let there = async {
            let mut watch = self.server.watch().await?;
            loop {
                let known = watch.next().await?;
                if known.iter().any(|phone| phone.serial == self.serial && phone.state == State::Device) {
                    return Ok::<_, Error>(());
                }
            }
        };
        matches!(timeout(limit, there).await, Ok(Ok(())))
    }

    /// Asks for a service of the phone, such as `exec:screencap -p`.
    async fn service(&self, name: &str) -> Result<Stream, Error> {
        let granted = async {
            let mut stream = self.server.stream().await?;
            stream.ask(&format!("host:transport:{}", self.serial)).await?;
            stream.ask(name).await?;
            Ok(stream)
        };
        timeout(PATIENCE, granted).await.map_err(|_| Error::TooSlow("asking the phone"))?
    }

    /// Runs a command to its end. Other programs on the phone and on this computer can see it, so it must not
    /// contain a secret; see [`Device::shell_with`].
    pub async fn shell(&self, command: &str) -> Result<Output, Error> {
        self.shell_with(command, &[]).await
    }

    /// Runs a command to its end and gives it something to read, which nobody else can see.
    pub async fn shell_with(&self, command: &str, input: &[u8]) -> Result<Output, Error> {
        let mut process = self.spawn(command).await?;
        process.write(input).await?;
        process.close_input().await?;
        process.output().await
    }

    /// Starts a command and stays connected to it.
    pub async fn spawn(&self, command: &str) -> Result<Process, Error> {
        self.service(&format!("shell,v2,raw:{command}")).await.map(Process::new)
    }

    /// Runs a command whose output is not text. There is no exit code.
    pub async fn exec(&self, command: &str) -> Result<Stream, Error> {
        self.service(&format!("exec:{command}")).await
    }

    /// Connects to a socket in the abstract namespace of the phone. Goes through the connection that is there, so
    /// no forwarding is set up that could be left behind.
    pub async fn socket(&self, name: &str) -> Result<Stream, Error> {
        self.service(&format!("localabstract:{name}")).await
    }

    /// Writes a file on the phone.
    pub async fn push(&self, bytes: &[u8], path: &str, mode: u32) -> Result<(), Error> {
        sync::push(self.service("sync:").await?, bytes, path, mode).await
    }

    /// What is known about a file on the phone, or `None` if there is none.
    pub async fn stat(&self, path: &str) -> Result<Option<Stat>, Error> {
        sync::stat(self.service("sync:").await?, path).await
    }
}
