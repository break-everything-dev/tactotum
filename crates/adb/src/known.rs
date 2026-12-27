//! Which phones the server knows.

use crate::{Error, Stream};

/// A phone as the server knows it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Known {
    /// Its serial number, or its address if it is connected by Wi-Fi.
    pub serial: String,
    /// Whether it can be used.
    pub state: State,
    /// Its model, such as `Pixel 9`.
    pub model: String,
    /// It hangs on a cable.
    pub usb: bool,
    /// A number that is never used twice, so that a phone which has come back can be told from one that stayed.
    pub transport: u64,
}

/// Whether a phone can be used.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum State {
    /// It can.
    Device,
    /// The question on the phone has not been answered with yes.
    Unauthorized,
    /// Linux does not let the server open it.
    NoPermission,
    /// It is known but does not answer.
    #[default]
    Offline,
    /// Something else, such as `recovery` or `bootloader`.
    Other(String),
}

/// What the server calls the states. `no permissions` is followed by advice in brackets.
const STATES: [&str; 13] = [
    "device",
    "offline",
    "unauthorized",
    "authorizing",
    "connecting",
    "no permissions",
    "recovery",
    "rescue",
    "sideload",
    "bootloader",
    "detached",
    "host",
    "unknown",
];

/// Reads the list, one phone on each line: `serial   state usb:1-1 product:x model:Pixel_9 device:y transport_id:3`.
pub(crate) fn parse(list: &str) -> Vec<Known> {
    list.lines().filter_map(parse_line).collect()
}

fn parse_line(line: &str) -> Option<Known> {
    // A name from the network may contain blanks, so the state is what separates the serial from the rest.
    let (at, state) = STATES
        .iter()
        .filter_map(|state| line.find(&format!(" {state}")).map(|at| (at, *state)))
        .filter(|(at, state)| line[at + 1 + state.len()..].chars().next().is_none_or(char::is_whitespace))
        .min_by_key(|(at, _)| *at)?;
    let rest = &line[at + 1 + state.len()..];
    let property = |name: &str| {
        rest.split_whitespace()
            .find_map(|word| word.strip_prefix(name)?.strip_prefix(':'))
            .unwrap_or_default()
    };
    Some(Known {
        serial: line[..at].trim().to_owned(),
        state: match state {
            "device" => State::Device,
            "unauthorized" | "authorizing" => State::Unauthorized,
            "no permissions" => State::NoPermission,
            "offline" | "connecting" => State::Offline,
            other => State::Other(other.to_owned()),
        },
        model: property("model").replace('_', " "),
        usb: !property("usb").is_empty() || state == "no permissions",
        transport: property("transport_id").parse().unwrap_or_default(),
    })
}

/// Tells whenever a phone comes, goes or changes.
#[derive(Debug)]
pub struct Watch {
    stream: Stream,
}

impl Watch {
    pub(crate) const fn new(stream: Stream) -> Self {
        Self { stream }
    }

    /// Waits for the next list. The first one comes at once. Fails when the server has ended. Must not be
    /// dropped before it returns if it is to be called again.
    pub async fn next(&mut self) -> Result<Vec<Known>, Error> {
        self.stream.text().await.map(|list| parse(&list))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phones_are_read_with_everything_that_the_server_tells() {
        let list = "\
SERIAL0001             device usb:1-4 product:tokay model:Pixel_9 device:tokay transport_id:3
SERIAL0002             unauthorized usb:1-5 transport_id:4
emulator-5554          offline transport_id:5
";
        let known = parse(list);
        assert_eq!(
            known[0],
            Known {
                serial: "SERIAL0001".into(),
                state: State::Device,
                model: "Pixel 9".into(),
                usb: true,
                transport: 3,
            }
        );
        assert_eq!((&known[1].state, known[1].transport), (&State::Unauthorized, 4));
        assert_eq!((&known[2].state, known[2].usb), (&State::Offline, false));
    }

    #[test]
    fn a_phone_without_permission_is_told_from_one_that_is_silent() {
        let line = "SERIAL0003             no permissions (missing udev rules? user is in the plugdev group); see [http://developer.android.com/tools/device.html] usb:1-3 transport_id:6";
        let known = parse(line);
        assert_eq!((known[0].serial.as_str(), &known[0].state), ("SERIAL0003", &State::NoPermission));
        assert!(known[0].usb);
    }

    #[test]
    fn a_name_from_the_network_may_contain_blanks() {
        let line =
            "adb-SERIAL-a1b2c3 (2)._adb-tls-connect._tcp device product:p model:M device:d transport_id:7";
        assert_eq!(parse(line)[0].serial, "adb-SERIAL-a1b2c3 (2)._adb-tls-connect._tcp");
    }

    #[test]
    fn nonsense_is_left_out() {
        assert_eq!(parse("\n   \nwhatever\n"), []);
    }
}
