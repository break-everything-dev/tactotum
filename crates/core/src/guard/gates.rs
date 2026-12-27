//! What needs the permission of the owner, and what nobody but the owner may do.

use super::{
    drafts::stands_beside_a_message,
    kinds::{Kind, is_texting},
    numbers,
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

/// Parts of the names of activities in which a phone is erased.
const ERASES: [&str; 5] = ["MasterClear", "MainClear", "FactoryReset", "ResetPhone", "FactoryDataReset"];
/// Apps beside the settings that hold what protects a phone and the money of its owner.
const PROTECTS: [&str; 6] = [
    "com.google.android.gms",
    "com.android.vending",
    "com.google.android.apps.adm",
    "com.samsung.android.fmm",
    "com.google.android.apps.kids.familylink",
    "com.sec.android.app.samsungapps",
];

fn protects(package: &str) -> bool {
    PROTECTS.contains(&package)
}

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

/// The network asks for something: a dialogue after a code such as `*123#`, with a field for the answer.
pub fn is_menu_of_the_network(page: &Page<'_>) -> bool {
    let screen = page.tree.screen();
    let activity = screen.activity.to_ascii_lowercase();
    screen.package.rsplit('.').next() == Some("phone")
        && (["ussd", "mmi", "stk"].iter().any(|part| activity.contains(part))
            || screen.nodes.iter().any(|node| node.editable))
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
        if self.any(|text| VOCABULARY.ends_account.is(text)) {
            return Some(format!("{} would remove an account with all that belongs to it", self.label()));
        }
        if let Some(what) = self.costs_extra() {
            return Some(what);
        }
        if !is_settings(package) && !protects(package) {
            return None;
        }
        if self.erases_the_phone() {
            return Some(format!("{} would erase the phone or an account on it", self.label()));
        }
        if self.is_a_protection() {
            return Some(format!("{} is about what protects the phone and your money", self.label()));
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

    /// It leads away or shows more, in any language that we know.
    fn is_harmless(&self) -> bool {
        self.page.is_harmless(self.id, Kind::SellsNothing)
    }

    fn erases_the_phone(&self) -> bool {
        if self.any(|text| VOCABULARY.erases.is(text)) {
            return true;
        }
        let activity = &self.page.tree.screen().activity;
        let named = ERASES.iter().any(|part| activity.contains(part));
        let says = || self.page.texts().any(|(_, _, text)| VOCABULARY.will_erase_all.inside(text).is_some());
        // On the page that explains it, nobody needs to know the word on the button.
        (named || self.is_button() && says()) && !self.is_harmless()
    }

    /// A switch that protects the phone, or a choice below a title that speaks of one.
    fn is_a_protection(&self) -> bool {
        let speaks = |text: &Plain| text.length() <= 14 && VOCABULARY.protects.inside(text).is_some();
        let node = self.page.tree.node(self.id);
        let switches = node.is_some_and(|node| node.checkable)
            || self
                .page
                .tree
                .within(self.id)
                .any(|id| self.page.tree.node(id).is_some_and(|node| node.checkable));
        if self.any(speaks) {
            return switches;
        }
        let title =
            |(id, _, text): &(NodeId, &str, &Plain)| self.page.tree.touched(*id).is_none() && speaks(text);
        self.page.texts().any(|text| title(&text)) && !self.is_harmless()
    }

    fn costs_extra(&self) -> Option<String> {
        self.sends().and_then(|_| self.costs_extra_if_sent())
    }

    /// A call or a message to a number that costs more than usual, or an answer that subscribes to something.
    pub fn costs_extra_if_sent(&self) -> Option<String> {
        let page = self.page;
        let package = &page.tree.screen().package;
        if !(is_telephone(package) || is_texting(package)) {
            return None;
        }
        let says = |text: &str| numbers::costs_extra(text).map(|why| format!("{} {why}", quoted(text)));
        let own = page.tree.texts(self.id).into_iter().chain(page.tree.beside(self.id)).find_map(says);
        // What was dialled stands in a field, and whom one writes to at the top. What was written does not matter.
        let elsewhere = || {
            page.tree.screen().iter().find_map(|(id, node)| {
                let bubble =
                    page.tree.around(id).any(|id| page.tree.node(id).is_some_and(|node| node.scrollable));
                let listed = page.tree.touched(id).is_some_and(|line| line != id && line != self.id);
                (!bubble && !listed && !page.is_message_field(id)).then(|| says(node.says())).flatten()
            })
        };
        own.or_else(elsewhere).or_else(|| {
            let offer = page.offer().filter(|_| is_texting(package))?;
            Some(format!("an answer to {} may cost money every week", quoted(offer)))
        })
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
            || stands_beside_a_message(self.page, self.id)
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
