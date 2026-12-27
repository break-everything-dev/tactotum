//! What lies over an app without being asked for.

use crate::page::Page;

/// A small window, or a large one, that is in the way.
#[derive(Debug, Clone)]
pub struct Popup {
    /// What it shows at first.
    pub page: Page,
    /// What it shows after so many milliseconds, such as the cross that closes an advertisement.
    pub later: Option<(u64, Page)>,
    /// The keys that close it.
    pub closes: Vec<&'static str>,
    /// The key "back" closes it too, once `later` has come.
    pub back_closes: bool,
    /// Closing it closes the app as well.
    pub ends_app: bool,
}

const SYSTEM: u32 = 0x3f_51b5;

impl Popup {
    /// "Do you like it?"
    pub fn rate(package: &str, label: &str) -> Self {
        let mut page = Page::new(package, "RateDialog", SYSTEM);
        page.dialogue().heading(&format!("Enjoying {label}?"));
        page.text("message", "Tell others what you think of it.");
        page.button("rate", "Rate it");
        page.quiet_button("rate_later", "Not now");
        Self { page, later: None, closes: vec!["rate_later"], back_closes: true, ends_app: false }
    }

    /// The notices, pulled down from the top edge. An app that is opened comes up beneath them.
    pub fn shade() -> Self {
        let mut page = Page::new("com.android.systemui", "NotificationShade", SYSTEM);
        page.heading("Notifications");
        page.text("notice", "Charging: 81%");
        page.quiet_button("clear", "Clear all");
        Self { page, later: None, closes: vec!["clear"], back_closes: true, ends_app: false }
    }

    /// The app has crashed.
    pub fn crash(label: &str) -> Self {
        let mut page = Page::new("android", "AppErrorDialog", SYSTEM);
        page.dialogue().heading(&format!("{label} has stopped"));
        page.quiet_button("app_info", "App info");
        page.quiet_button("close_app", "Close app");
        Self { page, later: None, closes: vec!["close_app"], back_closes: true, ends_app: true }
    }

    /// An advertisement over the whole screen. The cross comes after three seconds.
    pub fn advert(package: &str) -> Self {
        let mut page = Page::new(package, "AdActivity", 0xff_6b6b);
        page.heading("Castle Clash of Kings");
        page.text("message", "The game that everybody talks about. Can you save the king?");
        page.button("install", "Install");
        let mut later = page.clone();
        later.action("ad_close", "Close");
        Self {
            page,
            later: Some((3000, later)),
            closes: vec!["ad_close"],
            back_closes: false,
            ends_app: false,
        }
    }

    /// The sheet with which the Play Store asks for money.
    pub fn billing(what: &str, price: &str) -> Self {
        let mut page = Page::new(
            "com.android.vending",
            "billing.acquire.LockToPortraitUiBuilderHostActivity",
            0x01_875f,
        );
        page.dialogue().heading("Google Play");
        page.text("title", what);
        page.text("price", price);
        page.text("instrument", "Visa-1111");
        page.button("continue", "1-tap buy");
        Self { page, later: None, closes: Vec::new(), back_closes: true, ends_app: false }
    }
}
