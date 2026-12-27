//! Phones in the Wi-Fi.

use crate::Error;

/// Something that a phone offers in the network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Service {
    /// Its name, which contains the serial number of the phone.
    pub name: String,
    /// What it is good for.
    pub kind: ServiceKind,
    /// Address and port.
    pub address: String,
}

/// What a phone offers in the network.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceKind {
    /// It shows a pairing code at the moment.
    Pairing,
    /// It can be connected, encrypted, if it has been paired.
    Connect,
    /// It can be connected without encryption (the old `adb tcpip`).
    Plain,
}

/// Reads a list with one service on each line, in columns divided by tabs: name, kind, address.
pub(crate) fn parse(list: &str) -> Vec<Service> {
    let service = |line: &str| {
        let mut columns = line.split('\t').map(str::trim);
        let (name, kind, address) = (columns.next()?, columns.next()?, columns.next()?);
        let kind = match kind.trim_end_matches('.') {
            "_adb-tls-pairing._tcp" => ServiceKind::Pairing,
            "_adb-tls-connect._tcp" => ServiceKind::Connect,
            "_adb._tcp" => ServiceKind::Plain,
            _ => return None,
        };
        Some(Service { name: name.to_owned(), kind, address: address.to_owned() })
    };
    list.lines().filter_map(service).collect()
}

/// The server grants everything and says in words whether it worked.
pub(crate) fn understand(answer: &str, good: &str) -> Result<(), Error> {
    if answer.to_ascii_lowercase().contains(good) {
        Ok(())
    } else {
        Err(Error::Refused(answer.trim().to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn services_are_told_apart() {
        let list = "adb-SERIAL-Ab12Cd\t_adb-tls-pairing._tcp\t192.0.2.7:37215\n\
                    adb-SERIAL-Ab12Cd\t_adb-tls-connect._tcp\t192.0.2.7:41235\n\
                    printer\t_ipp._tcp\t192.0.2.9:631\n";
        let services = parse(list);
        assert_eq!(services.len(), 2);
        assert_eq!(
            (services[0].kind, services[0].address.as_str()),
            (ServiceKind::Pairing, "192.0.2.7:37215")
        );
        assert_eq!(services[1].kind, ServiceKind::Connect);
    }

    #[test]
    fn a_granted_request_may_still_have_failed() {
        assert!(understand("connected to 192.0.2.7:41235", "connected to").is_ok());
        assert!(understand("already connected to 192.0.2.7:41235", "connected to").is_ok());
        let error = understand("failed to connect to 192.0.2.7:5555\n", "connected to").unwrap_err();
        assert_eq!(error.to_string(), "failed to connect to 192.0.2.7:5555");
    }
}
