//! What can go wrong around a phone, in words for people.

use tactotum_core::ports::PhoneError;

/// What can go wrong with a phone outside of a run's single steps.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Trouble {
    /// There is no `adb` on this computer.
    #[error("the program adb is not installed on this computer")]
    NoAdb,
    /// ADB's server cannot be started or does not answer.
    #[error("adb does not answer: {0}")]
    AdbSilent(String),
    /// ADB does not know this phone.
    #[error("the phone is not connected")]
    NotConnected,
    /// The question on the phone has not been answered with yes.
    #[error("the phone has not allowed this computer yet")]
    NotAllowedYet,
    /// Linux does not let us open the USB device.
    #[error("this computer may not use the phone's cable connection")]
    NoPermission,
    /// Its Android is older than 9.
    #[error("this phone runs Android {0}, and Tactotum needs Android 9 or newer")]
    TooOld(String),
    /// The pairing code was wrong or has expired.
    #[error("the phone did not accept the pairing code")]
    NotPaired,
    /// Something went wrong while talking to the phone.
    #[error(transparent)]
    Phone(#[from] PhoneError),
    /// Anything else, in words for people.
    #[error("{0}")]
    Other(String),
}

impl Trouble {
    /// What can be done about it, in words for people.
    pub const fn hint(&self) -> Option<&'static str> {
        match self {
            Self::NoAdb => Some(
                "Install it: “sudo dnf install android-tools” on Fedora, “sudo apt install adb” on Debian and Ubuntu.",
            ),
            Self::AdbSilent(_) => Some("Try “adb kill-server” in a terminal, then plug the phone in again."),
            Self::NotConnected => Some("Plug it in, or connect it by Wi-Fi."),
            Self::NotAllowedYet => Some(
                "Unlock the phone and answer “Allow USB debugging?” with yes. Tick “Always allow” as well.",
            ),
            Self::NoPermission => Some(
                "Install the rules for Android phones (“android-udev-rules”, or “adb” on Debian and Ubuntu), then plug the phone in again.",
            ),
            Self::NotPaired => Some(
                "Open “Pair device with pairing code” on the phone once more. It shows a new code each time.",
            ),
            Self::TooOld(_) | Self::Phone(_) | Self::Other(_) => None,
        }
    }
}
