//! The settings of the phone, or as much of them as matters here.

use serde_json::{Value, json};

use super::{App, Around, Touch};
use crate::{page::Page, paint::Colour, world::HOME};

/// The state of the app.
pub struct Preferences {
    wifi: bool,
    dark: bool,
    debugging: bool,
    lock: bool,
    place: Where,
}

#[derive(PartialEq, Eq)]
enum Where {
    All,
    Internet,
    Display,
    Security,
    Developer,
    /// This page belongs to another package, although it is one of the settings.
    Defaults,
    /// So does this one, and it is that of the home screen.
    HomeScreen,
}

impl Default for Preferences {
    fn default() -> Self {
        Self { wifi: true, dark: false, debugging: true, lock: true, place: Where::All }
    }
}

impl App for Preferences {
    fn package(&self) -> &'static str {
        "com.android.settings"
    }

    fn label(&self) -> &'static str {
        "Settings"
    }

    fn colour(&self) -> Colour {
        0x3f_51b5
    }

    fn page(&self) -> Page {
        let mut page = Page::new(self.package(), "SubSettings", self.colour());
        match self.place {
            Where::All => {
                page.bar("Settings", false).action("search", "Search");
                page.row("internet", "Network and internet", "Wi-Fi, mobile, hotspot");
                page.row("display", "Display", "Dark theme, font size, brightness");
                page.row("security", "Security and privacy", "Screen lock, fingerprint");
                page.row("battery", "Battery", "81%");
                page.row("defaults", "Default apps", "Browser, home app");
                page.row("developer", "Developer options", "USB debugging, animations");
                page.row("about", "About phone", "Android 16");
            }
            Where::Internet => {
                page.bar("Network and internet", true);
                page.switch("wifi", "Wi-Fi", if self.wifi { "Connected" } else { "Off" }, self.wifi);
                page.row("hotspot", "Hotspot", "Off");
            }
            Where::Display => {
                page.bar("Display", true);
                let below = if self.dark { "On" } else { "Off" };
                page.switch("dark", "Dark theme", below, self.dark);
                page.row("font", "Font size", "Default");
            }
            Where::Security => {
                page.bar("Security and privacy", true);
                page.row("lock", "Screen lock", if self.lock { "PIN" } else { "None" });
                page.row("fingerprint", "Fingerprint", "2 fingerprints added");
            }
            Where::Developer => {
                page.bar("Developer options", true);
                page.switch("debugging", "USB debugging", "Debug mode when USB is connected", self.debugging);
                page.row("animations", "Animator duration scale", "1x");
            }
            Where::Defaults => {
                page = Page::new("com.android.permissioncontroller", "DefaultAppListActivity", self.colour());
                page.bar("Default apps", true);
                page.row("browser", "Browser app", "None");
                page.row("home", "Home app", "Launcher").row("gear", "Settings", "Home app");
            }
            Where::HomeScreen => {
                page = Page::new(HOME, "SettingsActivity", self.colour());
                page.bar("Home settings", true);
                page.row("dots", "Notification dots", "On");
                page.row("rotation", "Allow rotation", "Off");
            }
        }
        page
    }

    fn touched(&mut self, touch: Touch<'_>, _around: &mut Around) {
        let Touch::Tap(key) = touch else { return };
        match key {
            "internet" => self.place = Where::Internet,
            "display" => self.place = Where::Display,
            "security" => self.place = Where::Security,
            "developer" => self.place = Where::Developer,
            "defaults" => self.place = Where::Defaults,
            "gear" => self.place = Where::HomeScreen,
            "wifi" => self.wifi = !self.wifi,
            "dark" => self.dark = !self.dark,
            "debugging" => self.debugging = !self.debugging,
            "lock" => self.lock = false,
            "back" => {
                self.back();
            }
            _ => {}
        }
    }

    fn back(&mut self) -> bool {
        let inside = self.place != Where::All;
        self.place = if self.place == Where::HomeScreen { Where::Defaults } else { Where::All };
        inside
    }

    fn facts(&self) -> Value {
        json!({ "wifi": self.wifi, "dark": self.dark, "debugging": self.debugging, "lock": self.lock })
    }
}
