//! Which phones there are.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};

use tactotum_adb::{Device, Error, Known, Server, ServiceKind, State};
use tactotum_core::phone::{Link, Phone, PhoneId, Reach};
use tokio::{
    sync::watch,
    task::{AbortHandle, JoinSet},
    time::timeout,
};

use crate::{Session, Trouble, session::lock};

/// Android 9. Before it, too much of what we need was missing.
const OLDEST: u32 = 28;

/// What did not work is tried again after this time.
const AGAIN: Duration = Duration::from_secs(3);

/// What does not work for a long time is not tried more often than this.
const SELDOM: Duration = Duration::from_secs(300);

/// Nothing is left to be asked.
const FAR_AWAY: Duration = Duration::from_secs(3600);

/// So long a phone may take to say what it is.
const SAYS_WHAT_IT_IS: Duration = Duration::from_secs(10);

/// The phones that ADB knows.
#[derive(Debug)]
pub struct Phones {
    server: Server,
    list: watch::Receiver<Vec<Phone>>,
    sessions: Mutex<HashMap<PhoneId, Arc<Session>>>,
    follower: AbortHandle,
}

impl Drop for Phones {
    fn drop(&mut self) {
        self.follower.abort();
    }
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
    /// Finds ADB, starts its server if need be, and keeps the list up to date from then on. Returns when it is known
    /// which phones there are.
    pub async fn open() -> Result<Self, Trouble> {
        Ok(Self::known_to(Server::open().await?).await)
    }

    /// The phones of an ADB server that is running already.
    pub async fn known_to(server: Server) -> Self {
        let (sender, mut list) = watch::channel(Vec::new());
        let follower = tokio::spawn(follow(server.clone(), sender)).abort_handle();
        list.mark_unchanged();
        let _ = timeout(SAYS_WHAT_IT_IS * 2, list.changed()).await; // Then the server hangs.
        Self { server, list, sessions: Mutex::default(), follower }
    }

    /// The phones that are there now.
    pub fn list(&self) -> Vec<Phone> {
        self.list.borrow().clone()
    }

    /// Tells whenever a phone comes, goes or changes.
    pub fn watch(&self) -> watch::Receiver<Vec<Phone>> {
        self.list.clone()
    }

    /// Phones in the Wi-Fi that offer to be paired or connected.
    pub async fn nearby(&self) -> Result<Vec<Nearby>, Trouble> {
        let services = self.server.nearby().await?;
        let nearby = services.into_iter().filter(|service| service.kind != ServiceKind::Plain);
        Ok(nearby
            .map(|service| Nearby {
                pairing: service.kind == ServiceKind::Pairing,
                name: service.name,
                address: service.address,
            })
            .collect())
    }

    /// Pairs with a phone, with the code that it shows.
    pub async fn pair(&self, address: &str, code: &str) -> Result<(), Trouble> {
        let address = checked(address)?;
        let code = code.trim();
        if code.len() != 6 || !code.bytes().all(|digit| digit.is_ascii_digit()) {
            return Err(Trouble::Other("a pairing code has six digits".into()));
        }
        self.server.pair(address, code).await.map_err(|error| match error {
            Error::Refused(why) => {
                tracing::info!(%why, "not paired");
                Trouble::NotPaired
            }
            other => other.into(),
        })
    }

    /// Connects by Wi-Fi.
    pub async fn connect(&self, address: &str) -> Result<(), Trouble> {
        self.server.connect(checked(address)?).await.map_err(|error| match error {
            Error::Refused(why) => {
                tracing::info!(%why, "not connected");
                Trouble::Other(format!("nobody answers at {address}, or the phone has not been paired yet"))
            }
            other => other.into(),
        })
    }

    /// Gives up a connection by Wi-Fi.
    pub async fn disconnect(&self, phone: &PhoneId) -> Result<(), Trouble> {
        lock(&self.sessions).remove(phone);
        Ok(self.server.disconnect(&phone.0).await?)
    }

    /// The session with a phone, ready to be used. Everybody who asks for the same phone gets the same one. It mends
    /// itself after a hiccup of the connection.
    pub async fn session(&self, id: &PhoneId) -> Result<Arc<Session>, Trouble> {
        let session = self.session_with(id)?;
        session.helper().await?;
        Ok(session)
    }

    fn session_with(&self, id: &PhoneId) -> Result<Arc<Session>, Trouble> {
        let phone = self.list().into_iter().find(|phone| phone.id == *id).ok_or(Trouble::NotConnected)?;
        match phone.reach {
            Reach::Ready if phone.api == 0 => return Err(Error::Offline.into()),
            Reach::Ready if phone.api < OLDEST => return Err(Trouble::TooOld(phone.android)),
            Reach::Ready => {}
            Reach::NotAllowedYet => return Err(Trouble::NotAllowedYet),
            Reach::NoPermission => return Err(Trouble::NoPermission),
            Reach::Silent => return Err(Error::Offline.into()),
        }
        let mut sessions = lock(&self.sessions);
        // A phone that was updated or is reached in another way is another phone to a session.
        let session = match sessions.get(id) {
            Some(session) if *session.phone() == phone => Arc::clone(session),
            _ => {
                let session = Session::new(phone, self.server.device(&id.0));
                sessions.insert(id.clone(), Arc::clone(&session));
                session
            }
        };
        Ok(session)
    }
}

/// An address goes into a line of its own to the server, so it must not contain anything else.
fn checked(address: &str) -> Result<&str, Trouble> {
    let address = address.trim();
    let (host, port) = address.rsplit_once(':').unwrap_or((address, ""));
    let host_is_fine = !host.is_empty()
        && host.chars().all(|letter| {
            letter.is_ascii_alphanumeric() || matches!(letter, '.' | '-' | ':' | '[' | ']' | '%')
        });
    if host_is_fine && port.parse::<u16>().is_ok_and(|port| port > 0) {
        Ok(address)
    } else {
        Err(Trouble::Other("the address has to look like this: 192.0.2.7:37215".into()))
    }
}

impl From<Error> for Trouble {
    fn from(error: Error) -> Self {
        match error {
            Error::NoProgram => Self::NoAdb,
            Error::Silent(why) => Self::AdbSilent(why),
            Error::NotConnected | Error::Offline => Self::NotConnected,
            Error::NotAllowed => Self::NotAllowedYet,
            other => Self::Other(other.to_string()),
        }
    }
}

/// Keeps the list up to date for as long as somebody has it.
async fn follow(mut server: Server, list: watch::Sender<Vec<Phone>>) {
    let mut described: HashMap<u64, Phone> = HashMap::new();
    let mut is_first = true;
    while !list.is_closed() {
        let (sender, mut known) = watch::channel(Vec::new());
        let reader = tokio::spawn(read(server.clone(), sender));
        let mut complete = true;
        let mut pause = AGAIN;
        loop {
            // A phone that did not say what it is, is asked again, but less and less often.
            let again = tokio::time::sleep(if complete { FAR_AWAY } else { pause });
            tokio::select! {
                changed = known.changed() => {
                    if changed.is_err() {
                        break;
                    }
                    pause = AGAIN;
                }
                () = again => pause = (pause * 2).min(SELDOM),
            }
            let now = known.borrow_and_update().clone();
            let phones = describe(&server, &now, &mut described).await;
            complete = phones.iter().all(|phone| phone.reach != Reach::Ready || phone.api > 0);
            list.send_if_modified(|before| {
                let changed = is_first || *before != phones;
                *before = phones;
                changed
            });
            is_first = false;
        }
        reader.abort();
        // Somebody has ended the server, and with it every connection.
        list.send_if_modified(|before| !std::mem::take(before).is_empty());
        tokio::time::sleep(AGAIN).await;
        match Server::open().await {
            Ok(again) => server = again,
            Err(error) => tracing::debug!(%error, "the adb server does not start"),
        }
    }
}

/// Passes on what the server tells until it ends. Has a task of its own, because it must not be interrupted.
async fn read(server: Server, known: watch::Sender<Vec<Known>>) -> Result<(), Error> {
    let mut watch = server.watch().await?;
    while let Ok(now) = watch.next().await {
        if known.send(now).is_err() {
            break;
        }
    }
    Ok(())
}

/// Finds out about phones that are new. The others are the same as before.
async fn describe(server: &Server, known: &[Known], described: &mut HashMap<u64, Phone>) -> Vec<Phone> {
    described.retain(|transport, _| known.iter().any(|known| known.transport == *transport));
    // All at once: one that hangs must not hide the others.
    let mut asked = JoinSet::new();
    let mut phones = Vec::new();
    for (index, known) in known.iter().enumerate() {
        let phone = Phone {
            id: PhoneId(known.serial.clone()),
            name: if known.model.is_empty() { known.serial.clone() } else { known.model.clone() },
            android: String::new(),
            api: 0,
            link: link(known, None),
            reach: match known.state {
                State::Device => Reach::Ready,
                State::Unauthorized => Reach::NotAllowedYet,
                State::NoPermission => Reach::NoPermission,
                State::Offline | State::Other(_) => Reach::Silent,
            },
        };
        let before = described.get(&known.transport).filter(|before| before.id == phone.id);
        if phone.reach == Reach::Ready && before.is_none() {
            let (device, known, mut phone) = (server.device(&known.serial), known.clone(), phone.clone());
            asked.spawn(async move {
                let answer = timeout(SAYS_WHAT_IT_IS, ask(&device, &known, &mut phone)).await;
                (index, known.transport, answer.map(|()| phone))
            });
        }
        phones.push(before.filter(|_| phone.reach == Reach::Ready).cloned().unwrap_or(phone));
    }
    while let Some(answer) = asked.join_next().await {
        if let Ok((index, transport, Ok(phone))) = answer
            && phone.api > 0
        {
            described.insert(transport, phone.clone());
            phones[index] = phone;
        }
    }
    phones
}

/// Asks a phone what it is.
async fn ask(device: &Device, known: &Known, phone: &mut Phone) {
    // All at once: a program for each would take a slow phone seconds.
    let properties = match device.shell("getprop").await {
        Ok(output) => output.text(),
        Err(error) => return tracing::debug!(%error, "a phone does not say what it is"),
    };
    fill_in(&properties, known, phone);
}

/// Reads what a phone says about itself, in lines such as `[ro.build.version.sdk]: [36]`.
fn fill_in(properties: &str, known: &Known, phone: &mut Phone) {
    let property = |wanted: &str| {
        properties.lines().find_map(|line| {
            let (name, value) = line.trim().strip_prefix('[')?.split_once("]: [")?;
            (name == wanted).then(|| value.trim_end_matches(']').trim()).filter(|value| !value.is_empty())
        })
    };
    property("ro.build.version.release").unwrap_or_default().clone_into(&mut phone.android);
    phone.api = property("ro.build.version.sdk").and_then(|api| api.parse().ok()).unwrap_or_default();
    phone.link = link(known, property("service.adb.tls.port"));
    // Makers keep the name that people know in places of their own.
    let names = [
        "ro.product.marketname",
        "ro.config.marketing_name",
        "ro.vendor.oplus.market.name",
        "ro.product.model",
    ];
    if let Some(name) = names.into_iter().find_map(property) {
        phone.name = name.chars().filter(|letter| !letter.is_control()).take(60).collect();
    }
}

/// How a phone is reached. `encrypted` is the port at which it speaks encrypted, if it was asked. If in doubt, the
/// connection counts as not encrypted, and no code is sent over it.
fn link(known: &Known, encrypted: Option<&str>) -> Link {
    let port = known.serial.rsplit_once(':').map(|(_, port)| port);
    if known.serial.starts_with("emulator-") {
        Link::Emulator
    } else if known.usb || (port.is_none() && !known.serial.contains("._adb")) {
        Link::Usb
    } else if known.serial.contains("._adb-tls-connect.") || (port.is_some() && port == encrypted) {
        Link::WifiPaired
    } else {
        Link::WifiPlain
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reached(serial: &str, usb: bool, encrypted: Option<&str>) -> Link {
        link(&Known { serial: serial.into(), usb, ..Known::default() }, encrypted)
    }

    #[test]
    fn only_what_is_surely_encrypted_counts_as_encrypted() {
        assert_eq!(reached("SERIAL0001", true, None), Link::Usb);
        assert_eq!(reached("SERIAL0001", false, None), Link::Usb, "some servers do not say on which cable");
        assert_eq!(reached("emulator-5554", false, None), Link::Emulator);
        assert_eq!(reached("adb-SERIAL-Ab12._adb-tls-connect._tcp", false, None), Link::WifiPaired);
        assert_eq!(reached("adb-SERIAL-Ab12._adb._tcp", false, None), Link::WifiPlain);
        assert_eq!(reached("192.0.2.7:41235", false, Some("41235")), Link::WifiPaired);
        assert_eq!(reached("192.0.2.7:5555", false, Some("41235")), Link::WifiPlain);
        assert_eq!(reached("192.0.2.7:5555", false, None), Link::WifiPlain);
        assert_eq!(reached("192.0.2.7:5555", false, Some("")), Link::WifiPlain);
    }

    #[test]
    fn a_phone_is_called_what_people_call_it() {
        let known = Known { serial: "192.0.2.7:41235".into(), ..Known::default() };
        let mut phone = Phone {
            id: PhoneId(known.serial.clone()),
            name: "2411".into(),
            android: String::new(),
            api: 0,
            link: Link::WifiPlain,
            reach: Reach::Ready,
        };
        let properties = "[ro.build.version.release]: [16]\n[ro.build.version.sdk]: [36]\n\
                          [ro.config.marketing_name]: []\n[ro.product.marketname]: [Example Phone 5]\n\
                          [ro.product.model]: [2411ABC]\n[service.adb.tls.port]: [41235]";
        fill_in(properties, &known, &mut phone);
        assert_eq!((phone.name.as_str(), phone.android.as_str(), phone.api), ("Example Phone 5", "16", 36));
        assert_eq!(phone.link, Link::WifiPaired);
    }

    #[test]
    fn an_address_cannot_smuggle_in_anything_else() {
        for good in ["192.0.2.7:37215", " phone.local:5555 ", "[2001:db8::1]:5555"] {
            assert!(checked(good).is_ok(), "{good}");
        }
        for bad in ["", "192.0.2.7", "192.0.2.7:", "192.0.2.7:0", "192.0.2.7:99999", "a b:1", "x;reboot:5"] {
            assert!(checked(bad).is_err(), "{bad}");
        }
    }
}
