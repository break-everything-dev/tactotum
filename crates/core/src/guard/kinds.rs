//! What kind of app it is, as far as that matters for money.

use std::sync::LazyLock;

use super::apps::{Known, split_camel};

/// How an app deals with money.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// It charges a stored card with one tap: rides, food, parking, tickets, travel, shops, donations.
    Charges,
    /// The same, and it installs apps.
    Store,
    /// It is not known, but its name says that it sells something.
    Sells,
    /// Its pages belong to others, so the address decides.
    Browser,
    /// It does what it is told in words.
    Assistant,
    /// People talk there, also about money.
    Talk,
    /// It looks like an app for money, and its owner has said that it is none.
    Suspected,
    /// Whatever amounts it shows, it cannot charge anything.
    SellsNothing,
    /// Anything else.
    Unknown,
}

struct Lists {
    charging: Known,
    browsers: Known,
    assistants: Known,
    talk: Known,
    texting: Known,
    sell_nothing: Known,
    stores: Known,
}

static LISTS: LazyLock<Lists> = LazyLock::new(|| {
    let file = include_str!("data/kinds.txt");
    let section = |name: &str| {
        let after = file.split_once(&format!("\n[{name}]\n")).map_or("", |(_, after)| after);
        Known::read(&[after.split_once("\n[").map_or(after, |(section, _)| section)])
    };
    Lists {
        charging: Known::read(&[include_str!("data/charging.txt")]),
        browsers: section("browsers"),
        assistants: section("assistants"),
        talk: section("talk"),
        texting: section("texting"),
        sell_nothing: section("sell_nothing"),
        stores: section("stores"),
    }
});

/// Words in the name or the package of an app that sells something.
const SELLS: [&str; 49] = [
    "taxi",
    "taxis",
    "cab",
    "cabs",
    "ride",
    "rides",
    "rideshare",
    "scooter",
    "scooters",
    "parking",
    "park",
    "parken",
    "delivery",
    "lieferdienst",
    "ticket",
    "tickets",
    "ticketing",
    "booking",
    "bookings",
    "hotel",
    "hotels",
    "hostel",
    "flight",
    "flights",
    "airline",
    "airlines",
    "airways",
    "travel",
    "travels",
    "shop",
    "shops",
    "shopping",
    "store",
    "stores",
    "market",
    "marketplace",
    "mart",
    "grocery",
    "groceries",
    "supermarket",
    "pizza",
    "pizzeria",
    "burger",
    "donate",
    "charity",
    "auction",
    "auctions",
    "recharge",
    "topup",
];

impl Kind {
    /// Looks an app up.
    pub fn of(package: &str, label: &str) -> Self {
        let lists = &*LISTS;
        if lists.stores.has(package) {
            Self::Store
        } else if lists.charging.has(package) {
            Self::Charges
        } else if lists.browsers.has(package) {
            Self::Browser
        } else if lists.assistants.has(package) {
            Self::Assistant
        } else if lists.talk.has(package) {
            Self::Talk
        } else if lists.sell_nothing.has(package) {
            Self::SellsNothing
        } else if names_a_seller(package, label) {
            Self::Sells
        } else {
            Self::Unknown
        }
    }
}

/// The app writes to numbers of the telephone, some of which cost extra.
pub fn is_texting(package: &str) -> bool {
    LISTS.texting.has(package)
}

fn names_a_seller(package: &str, label: &str) -> bool {
    let words = label.split(|letter: char| !letter.is_alphanumeric()).flat_map(split_camel);
    // The first part of a package is a country or `com`.
    let parts = package.split('.').skip(1).flat_map(|part| part.split('_')).flat_map(split_camel);
    words.chain(parts).any(|word| SELLS.contains(&word.to_lowercase().as_str()))
}
