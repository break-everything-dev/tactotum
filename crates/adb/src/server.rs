//! The ADB server.

use std::time::Duration;

use tokio::time::timeout;

use crate::{Address, Device, Error, Known, Service, Stream, Watch, known, program, wifi};

/// For questions that the server answers by itself.
const SOON: Duration = Duration::from_secs(5);
/// For those that need the network.
const LATER: Duration = Duration::from_secs(20);

/// The ADB server, which knows the phones.
#[derive(Debug, Clone)]
pub struct Server {
    address: Address,
}

impl Server {
    /// Finds the server where `adb` itself would look, and starts it if nobody answers.
    pub async fn open() -> Result<Self, Error> {
        let server = Self::at(Address::from_env());
        match server.version().await {
            Ok(_) => {}
            Err(Error::Io(_)) if server.address.is_here() => {
                program::start_server().await?;
                server.version().await?;
            }
            Err(Error::Io(error)) => return Err(Error::Silent(error.to_string())),
            Err(error) => return Err(error),
        }
        Ok(server)
    }

    /// The server at an address, whether or not it is there.
    pub const fn at(address: Address) -> Self {
        Self { address }
    }

    /// Which version it has. Newer programs replace an older server, so this may change.
    pub async fn version(&self) -> Result<u32, Error> {
        let text = self.question("host:version", SOON, "asking the adb server").await?;
        u32::from_str_radix(&text, 16).map_err(|_| Error::Nonsense(text.escape_debug().to_string()))
    }

    /// The phones that are there now.
    pub async fn list(&self) -> Result<Vec<Known>, Error> {
        Ok(known::parse(&self.question("host:devices-l", SOON, "asking for the phones").await?))
    }

    /// The phones, now and whenever something changes.
    pub async fn watch(&self) -> Result<Watch, Error> {
        let mut stream = self.stream().await?;
        stream.ask("host:track-devices-l").await?;
        Ok(Watch::new(stream))
    }

    /// One phone, by its serial number.
    pub fn device(&self, serial: impl Into<String>) -> Device {
        Device::new(self.clone(), serial.into())
    }

    /// Pairs with a phone that shows a code. The code goes over the local socket, not into a command line.
    pub async fn pair(&self, address: &str, code: &str) -> Result<(), Error> {
        let answer = self.question(&format!("host:pair:{code}:{address}"), LATER, "pairing").await?;
        wifi::understand(&answer, "successfully paired")
    }

    /// Connects to a phone by Wi-Fi.
    pub async fn connect(&self, address: &str) -> Result<(), Error> {
        let answer = self.question(&format!("host:connect:{address}"), LATER, "connecting").await?;
        wifi::understand(&answer, "connected to")
    }

    /// Gives up a connection by Wi-Fi.
    pub async fn disconnect(&self, address: &str) -> Result<(), Error> {
        self.question(&format!("host:disconnect:{address}"), SOON, "disconnecting").await.map(drop)
    }

    /// What phones in the Wi-Fi offer.
    pub async fn nearby(&self) -> Result<Vec<Service>, Error> {
        Ok(wifi::parse(&self.question("host:mdns:services", SOON, "looking around").await?))
    }

    async fn question(&self, service: &str, limit: Duration, what: &'static str) -> Result<String, Error> {
        let answer = async {
            let mut stream = self.stream().await?;
            stream.ask(service).await?;
            stream.text().await
        };
        timeout(limit, answer).await.map_err(|_| Error::TooSlow(what))?
    }

    pub(crate) async fn stream(&self) -> Result<Stream, Error> {
        Ok(Stream::connect(&self.address).await?)
    }
}
