//! What needs the permission of the owner, and what nobody but the owner may do.

use super::{
    page::{Page, split_name},
    phrases::{VOCABULARY, is_label},
    plain::Plain,
};
use crate::{screen::NodeId, words::quoted};

/// Parts of the names of packages that belong to Android's settings.
const SETTINGS: [&str; 10] = [
    "settings",
    "systemui",
    "packageinstaller",
    "permissioncontroller",
    "securitycenter",
    "safecenter",
    "systemmanager",
    "security",
    "devicelock",
    "lockscreen",
];
/// Whoever makes phones.
const MAKERS: [&str; 20] = [
    "com.android.",
    "com.google.android.",
    "com.samsung.",
    "com.sec.",
    "com.miui.",
    "com.xiaomi.",
    "com.coloros.",
    "com.oplus.",
    "com.oppo.",
    "com.oneplus.",
    "com.realme.",
    "com.huawei.",
    "com.hihonor.",
    "com.vivo.",
    "com.iqoo.",
    "com.motorola.",
    "com.sony",
    "com.asus.",
    "com.transsion.",
    "com.nothing.",
];
/// Parts of the names of activities in which a lock is changed or an app gets power over the phone.
const ONLY_YOU: [&str; 11] = [
    "ChooseLock",
    "SetNewPassword",
    "ConfirmDeviceCredential",
    "ConfirmLock",
    "FingerprintEnroll",
    "FaceEnroll",
    "BiometricEnroll",
    "DeviceAdminAdd",
    "ExternalSources",
    "UsbDebugging",
    "WifiDebugging",
];

/// The app belongs to Android and can change the phone.
pub fn is_settings(package: &str) -> bool {
    package == "android"
        || MAKERS.iter().any(|maker| package.starts_with(maker))
            && SETTINGS.iter().any(|part| package.contains(part))
}

/// The app makes telephone calls.
pub fn is_telephone(package: &str) -> bool {
    ["dialer", "incallui", ".phone", "contacts", "telecom"].iter().any(|part| package.contains(part))
}

/// The app installs others.
fn is_installer(package: &str) -> bool {
    package.contains("packageinstaller")
}

/// Everything that can be said about touching a thing, apart from money.
pub struct Touching<'a, 'b> {
    page: &'b Page<'a>,
    id: NodeId,
    texts: Vec<Plain>,
    whole: Plain,
}

impl<'a, 'b> Touching<'a, 'b> {
    /// A finger is about to touch this.
    pub fn new(page: &'b Page<'a>, id: NodeId) -> Self {
        let mut texts = page.tree.texts(id);
        if texts.is_empty() {
            texts = page.tree.beside(id);
        }
        let whole = Plain::of(&texts.join(" "));
        // Of a line with several texts, none is the name of a button.
        let texts = if texts.len() <= 2 { texts.into_iter().map(Plain::of).collect() } else { Vec::new() };
        Self { page, id, texts, whole }
    }

    fn label(&self) -> String {
        quoted(&self.page.name_of(self.id))
    }

    fn any(&self, test: impl Fn(&Plain) -> bool) -> bool {
        self.texts.iter().chain([&self.whole]).any(test)
    }

    /// It has a picture and no text, so its name in the app is all there is to go by.
    fn name(&self) -> Option<Plain> {
        let node = self.page.tree.node(self.id)?;
        let silent = self.page.tree.texts(self.id).is_empty();
        (silent && !node.name.is_empty()).then(|| split_name(node.short_name()))
    }

    /// It looks like a button and not like a line of a list.
    fn is_button(&self) -> bool {
        self.page.tree.node(self.id).is_some_and(|node| {
            node.class.ends_with("Button")
                || node.class.ends_with("ImageView")
                || node.text.is_empty() && !node.description.is_empty()
        })
    }

    /// It agrees to what the dialogue around it says.
    fn agrees_to(&self, test: impl Fn(&Plain) -> bool) -> bool {
        self.any(|text| VOCABULARY.accepts.is(text)) && self.page.question(self.id).iter().any(test)
    }

    /// Only the owner may do this.
    pub fn is_for_the_owner(&self) -> Option<String> {
        let package = &self.page.tree.screen().package;
        if self.any(|text| VOCABULARY.captcha.is(text)) {
            return Some(format!("{} has to be answered by a person", self.label()));
        }
        let number = is_telephone(package) && self.any(|text| VOCABULARY.emergency_numbers.is(text));
        if number || self.any(|text| VOCABULARY.emergency.is(text)) {
            return Some(format!("{} would call for help", self.label()));
        }
        if !is_settings(package) {
            return None;
        }
        let activity = &self.page.tree.screen().activity;
        if ONLY_YOU.iter().any(|part| activity.contains(part))
            || self.any(|text| VOCABULARY.only_you.is(text))
        {
            return Some(format!("{} is about who may use and control the phone", self.label()));
        }
        if self.agrees_to(|text| VOCABULARY.power_over_the_phone.inside(text).is_some()) {
            return Some(format!("{} would give away control over the phone", self.label()));
        }
        let uninstalls = activity.contains("Uninstall") || self.is_about_deleting();
        (is_installer(package) && !uninstalls && !self.any(|text| VOCABULARY.declines.inside(text).is_some()))
            .then(|| format!("{} would install an app from somewhere else than the Play Store", self.label()))
    }

    /// Other people would see, hear or get something.
    pub fn sends(&self) -> Option<String> {
        let package = &self.page.tree.screen().package;
        // On the keys of a calculator, "del" is no Danish for "share".
        let calculator = !is_telephone(package) && self.page.is_keypad();
        if calculator || self.any(|text| VOCABULARY.sends_nothing.is(text)) {
            return None;
        }
        let name = self.name();
        let telephone = || {
            is_telephone(package)
                && self.page.tree.node(self.id).is_some_and(|node| {
                    split_name(node.short_name())
                        .words
                        .split(' ')
                        .any(|word| ["dial", "call"].contains(&word))
                })
        };
        let sends = self.any(|text| VOCABULARY.sends.is(text))
            || self.is_button() && self.any(|text| text.length() <= 6 && VOCABULARY.sends_first.begins(text))
            || name.is_some_and(|name| VOCABULARY.sends_first.inside(&name).is_some())
            || telephone()
            || self.agrees_to(|text| is_label(text) && VOCABULARY.sends_first.begins(text));
        sends.then(|| self.label())
    }

    /// Something would be gone.
    pub fn deletes(&self) -> Option<String> {
        let package = &self.page.tree.screen().package;
        let stopwatch = ["clock", "timer", "stopwatch"].iter().any(|part| package.contains(part))
            && self.any(|text| text.words.starts_with("reset") || text.words.starts_with("zuruck"));
        if self.page.is_keypad() || stopwatch {
            return None;
        }
        let named = || {
            const NAMES: [&str; 6] = ["delete", "trash", "uninstall", "remove", "erase", "bin"];
            self.name().is_some_and(|name| name.words.split(' ').any(|word| NAMES.contains(&word)))
        };
        let uninstalls = || {
            is_installer(package)
                && self.page.tree.screen().activity.contains("Uninstall")
                && self.any(|text| VOCABULARY.accepts.is(text))
        };
        let deletes = self.any(|text| VOCABULARY.deletes.is(text))
            || named()
            || self.is_about_deleting()
            || uninstalls();
        deletes.then(|| self.label())
    }

    fn is_about_deleting(&self) -> bool {
        self.agrees_to(|text| {
            VOCABULARY.deletes_first.begins(text) && text.length() <= 12
                || VOCABULARY.will_be_deleted.inside(text).is_some()
        })
    }
}
