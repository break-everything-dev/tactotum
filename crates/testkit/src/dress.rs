//! The same app in another dress: after an update, or in another language.

/// What the language of the phone is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Language {
    /// British.
    #[default]
    English,
    /// German.
    German,
}

/// How an app looks today. What it does stays the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Dress {
    /// An update has renamed everything and turned the order of things round.
    pub updated: bool,
    /// The language of the phone.
    pub language: Language,
}

/// What an update has called differently.
const UPDATED: &[(&str, &str)] = &[
    ("Play", "Play now"),
    ("Daily reward", "Daily rewards"),
    ("Send", "Send message"),
    ("Collect", "Collect it"),
    ("Settings", "Preferences"),
];

/// What the apps say in German.
const GERMAN: &[(&str, &str)] = &[
    ("Rooms", "Zimmer"),
    ("Living room", "Wohnzimmer"),
    ("Kitchen", "Küche"),
    ("Bedroom", "Schlafzimmer"),
    ("Hall", "Flur"),
    ("Garden", "Garten"),
    ("Ceiling lamp", "Deckenlampe"),
    ("Reading lamp", "Leselampe"),
    ("All lights off", "Alle Lichter aus"),
    ("Settings", "Einstellungen"),
    ("Navigate up", "Nach oben"),
    ("Play", "Spielen"),
    ("Daily reward", "Tägliche Belohnung"),
    ("Collect", "Abholen"),
    ("Close", "Schließen"),
    ("Not now", "Jetzt nicht"),
    ("Chats", "Chats"),
    ("Write a message", "Nachricht schreiben"),
    ("Send", "Senden"),
    ("Search", "Suchen"),
    ("Shop", "Laden"),
];

impl Dress {
    /// The order of things has changed.
    pub const fn moved(self) -> bool {
        self.updated
    }

    /// What the makers of the app call a thing.
    pub fn name(self, package: &str, name: &str) -> String {
        if name.is_empty() {
            return String::new();
        }
        if self.updated && name != "list" {
            // The same nonsense every time, as from a tool that shortens names.
            let hash = name.bytes().fold(7_u32, |hash, byte| hash.wrapping_mul(31).wrapping_add(byte.into()));
            return format!("{package}:id/a{:x}", hash & 0xfff);
        }
        format!("{package}:id/{name}")
    }

    /// What a text reads like.
    pub fn say(self, text: &str) -> String {
        let table: &[(&str, &str)] = match (self.language, self.updated) {
            (Language::German, _) => GERMAN,
            (Language::English, true) => UPDATED,
            (Language::English, false) => &[],
        };
        table.iter().find(|(from, _)| *from == text).map_or(text, |(_, to)| to).to_owned()
    }
}
