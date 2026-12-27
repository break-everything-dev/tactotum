//! What is known about a phone and its apps.

use serde::{Deserialize, Serialize};

use crate::screen::Size;

/// What ADB calls the phone: a serial number, or an address if it is connected by Wi-Fi.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PhoneId(pub String);

/// How the phone is reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Link {
    /// By cable.
    Usb,
    /// By Wi-Fi, paired and encrypted (Android 11 and newer).
    WifiPaired,
    /// By Wi-Fi without encryption (the old `adb tcpip`). Codes are not sent over it.
    WifiPlain,
    /// A phone that only exists in this computer.
    Emulator,
}

/// Whether it can be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reach {
    /// Ready.
    Ready,
    /// The question "Allow USB debugging?" on the phone has not been answered with yes.
    NotAllowedYet,
    /// Linux does not let us open the USB device.
    NoPermission,
    /// ADB knows it, but it does not answer.
    Silent,
}

/// A phone or tablet that ADB knows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Phone {
    /// What ADB calls it.
    pub id: PhoneId,
    /// What people call it, such as `Pixel 9`.
    pub name: String,
    /// Android's version, such as `16`. Empty as long as it cannot be asked.
    pub android: String,
    /// Android's interface level, such as 36. Zero as long as it cannot be asked.
    pub api: u32,
    /// How it is reached.
    pub link: Link,
    /// Whether it can be used.
    pub reach: Reach,
}

/// What a phone is doing at the moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Presence {
    /// The screen is on.
    pub awake: bool,
    /// The lock screen is in front and wants a code.
    pub locked: bool,
    /// How long ago somebody last touched it, in seconds, if Android says so.
    pub idle_seconds: Option<u64>,
    /// A call is ringing or going on.
    pub in_call: bool,
    /// How full the battery is, in percent.
    pub battery: u8,
    /// It is being charged.
    pub charging: bool,
    /// How large the screen is, as it is turned now.
    pub size: Size,
}

/// An app that can be opened.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct App {
    /// Its package, such as `com.example.player`.
    pub package: String,
    /// The name under its icon.
    pub label: String,
    /// Which version it has. A new one may look different.
    pub version: String,
    /// What it has told Android about dealing with money.
    pub money: MoneySigns,
}

/// What an app tells Android about itself that hints at money. Gathered by the helper.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct MoneySigns {
    /// It can pay by NFC in shops.
    pub pays_by_nfc: bool,
    /// It opens links that ask for money, such as `upi:`, `bitcoin:` or `lightning:`.
    pub opens_payment_links: bool,
}
