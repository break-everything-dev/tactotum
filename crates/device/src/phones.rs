//! Which phones there are.

use std::sync::Arc;

use tactotum_core::phone::{Phone, PhoneId};
use tokio::sync::watch;

use crate::{Session, Trouble};

/// The phones that ADB knows.
#[derive(Debug)]
pub struct Phones {
    list: watch::Sender<Vec<Phone>>,
}

/// A phone in the Wi-Fi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nearby {
    /// Its name in the network.
    pub name: String,
    /// Address and port.
    pub address: String,
    /// It waits for a pairing code. Otherwise it can be connected at once.
    pub pairing: bool,
}

impl Phones {
    /// Finds ADB, starts its server if need be, and keeps the list up to date from then on.
    pub async fn open() -> Result<Self, Trouble> {
        Err(Trouble::NoAdb)
    }

    /// The phones that are there now.
    pub fn list(&self) -> Vec<Phone> {
        self.list.borrow().clone()
    }

    /// Tells whenever a phone comes, goes or changes.
    pub fn watch(&self) -> watch::Receiver<Vec<Phone>> {
        self.list.subscribe()
    }

    /// Phones in the Wi-Fi that offer to be paired or connected.
    pub async fn nearby(&self) -> Result<Vec<Nearby>, Trouble> {
        Err(Trouble::NoAdb)
    }

    /// Pairs with a phone, with the code that it shows.
    pub async fn pair(&self, _address: &str, _code: &str) -> Result<(), Trouble> {
        Err(Trouble::NoAdb)
    }

    /// Connects by Wi-Fi.
    pub async fn connect(&self, _address: &str) -> Result<(), Trouble> {
        Err(Trouble::NoAdb)
    }

    /// Gives up a connection by Wi-Fi.
    pub async fn disconnect(&self, _phone: &PhoneId) -> Result<(), Trouble> {
        Err(Trouble::NoAdb)
    }

    /// The session with a phone. Everybody who asks for the same phone gets the same one. It is opened at the
    /// first call and mends itself after a hiccup of the connection.
    pub async fn session(&self, _phone: &PhoneId) -> Result<Arc<Session>, Trouble> {
        Err(Trouble::NoAdb)
    }
}
