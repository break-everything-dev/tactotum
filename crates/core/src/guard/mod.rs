//! The gate that every gesture passes. See decision 5 and `docs/guard.md`.
//!
//! [`Phone::act`](crate::ports::Phone::act) takes a [`Cleared`] intent, and [`Guard::clear`] is the only way to
//! get one.

mod apps;
mod care;
mod drafts;
mod fields;
mod gates;
mod hosts;
mod kinds;
mod money;
mod numbers;
mod page;
mod phrases;
mod plain;

use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
};

use crate::{
    gesture::{Gesture, Intent, Key, Target},
    phone::App,
    screen::{NodeId, Screen},
    settings::Settings,
    task::Allowed,
    words::{comparable, quoted},
};
use care::Care;
pub use drafts::{field_of, is_beside_a_message, is_same, is_same_field, stands_in};
pub use fields::Field;
use gates::Touching;
use hosts::Address;
use kinds::Kind;
use page::Page;
use phrases::VOCABULARY;
use plain::Plain;

/// An intent that the guard has let through. Cannot be made anywhere else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cleared(Intent);

impl Cleared {
    /// What was let through.
    pub const fn intent(&self) -> &Intent {
        &self.0
    }
}

/// Why a gesture was not let through.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    /// The app deals with money. The run ends.
    #[error("{label} is out of bounds: {why}")]
    App {
        /// What people call the app.
        label: String,
        /// How we know.
        why: String,
    },
    /// This screen deals with money. The run ends.
    #[error("this screen is about money: {0}")]
    Money(String),
    /// Touching this could pay for something or lead straight there. The rest of the screen is harmless, so there
    /// may be another way.
    #[error("this could spend money: {0}")]
    Pay(String),
    /// Nobody can tell what it would do, so it might do anything.
    #[error("nobody can tell what this would do: {0}")]
    Blind(String),
    /// Nobody but the owner may do this, whatever the task says. The run ends and says so.
    #[error("only you may do this: {0}")]
    OnlyYou(String),
    /// The task may not send or publish anything. Its owner can be asked.
    #[error("this would send something: {0}")]
    Send(String),
    /// The task may not delete anything. Its owner can be asked.
    #[error("this would delete something: {0}")]
    Delete(String),
    /// The task may not use this app.
    #[error("the task may not use {0}")]
    NotThisApp(String),
}

impl Refusal {
    /// What kind of refusal this is, for a log that must not repeat what is on the screen.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::App { .. } => "an app for money",
            Self::Money(_) => "a page about money",
            Self::Pay(_) => "could spend money",
            Self::Blind(_) => "nobody can tell what it does",
            Self::OnlyYou(_) => "only the owner may do it",
            Self::Send(_) => "would send something",
            Self::Delete(_) => "would delete something",
            Self::NotThisApp(_) => "not an app of this task",
        }
    }
}

/// Why an app is out of bounds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutOfBounds {
    /// What people call the app.
    pub label: String,
    /// How we know, in words for people.
    pub why: String,
    /// It was only suspected, so its owner may declare it harmless.
    pub only_suspected: bool,
}

/// Knows which apps and which screens are about money.
#[derive(Debug, Clone, Default)]
pub struct Guard {
    out_of_bounds: BTreeMap<String, OutOfBounds>,
    labels: BTreeMap<String, String>,
    harmless: BTreeSet<String>,
    /// Those that would be out of bounds if their owner had not said that they are harmless. One click can be a mistake,
    /// so they are watched all the more.
    suspected: BTreeSet<String>,
}

impl Guard {
    /// Judges the apps of a phone.
    pub fn new(apps: &[App], settings: &Settings) -> Self {
        let harmless: BTreeSet<String> = settings.harmless.iter().cloned().collect();
        let mut out_of_bounds = BTreeMap::new();
        for app in apps {
            if let Some(found) = judge(app, &harmless) {
                out_of_bounds.insert(app.package.clone(), found);
            }
        }
        for package in &settings.out_of_bounds {
            let label = apps.iter().find(|app| app.package == *package).map_or(package, |app| &app.label);
            let why = "you have put it on the list".to_owned();
            out_of_bounds
                .insert(package.clone(), OutOfBounds { label: label.clone(), why, only_suspected: false });
        }
        let labels = apps.iter().map(|app| (app.package.clone(), app.label.clone())).collect();
        let suspected = |app: &&App| harmless.contains(&app.package) && apps::judge(app).is_some();
        let suspected = apps.iter().filter(suspected).map(|app| app.package.clone()).collect();
        Self { out_of_bounds, labels, harmless, suspected }
    }

    /// Why an app is out of bounds, or `None` if it is not.
    pub fn app(&self, package: &str) -> Option<&OutOfBounds> {
        self.out_of_bounds.get(package)
    }

    /// The app that people call so, if it is out of bounds.
    pub fn app_called(&self, label: &str) -> Option<&OutOfBounds> {
        let wanted = comparable(label);
        self.out_of_bounds.values().find(|app| !wanted.is_empty() && comparable(&app.label) == wanted)
    }

    /// All packages that are out of bounds, for the helper, which looks once more.
    pub fn packages(&self) -> impl Iterator<Item = &str> {
        self.out_of_bounds.keys().map(String::as_str)
    }

    /// Lets a gesture through, or says why not.
    ///
    /// Leaving is always possible: the key "home" and opening another app are judged by where they lead, and not by
    /// what is in front.
    pub fn clear(&self, screen: &Screen, gesture: Gesture, allowed: &Allowed) -> Result<Cleared, Refusal> {
        match &gesture {
            Gesture::Press(Key::Home) => {}
            Gesture::Open { package, .. } => self.may_use(package, allowed)?,
            _ => {
                self.may_touch(screen, allowed, matches!(gesture, Gesture::Press(_)))?;
                let page = Page::new(screen);
                if let Some(why) = self.till(&page) {
                    return Err(Refusal::Money(why));
                }
                self.may_do(&page, &gesture, allowed)?;
            }
        }
        Ok(Cleared(Intent { gesture, seen: screen.generation, look: screen.look }))
    }

    /// Why this screen is about money, or `None` if it is not. For whoever wants to know before touching anything.
    pub fn about_money(&self, screen: &Screen) -> Option<Refusal> {
        let app = self.may_touch(screen, &Allowed::default(), true).err();
        app.or_else(|| self.till(&Page::new(screen)).map(Refusal::Money))
    }

    /// Why this screen is a till: by what is on it, by whose page it is, or because the telephone network asks something.
    fn till(&self, page: &Page<'_>) -> Option<String> {
        if gates::is_menu_of_the_network(page) {
            return Some("the telephone network asks for something, which can move money".into());
        }
        if let Address::Till(why) = hosts::judge(page, self.kind(page.tree.screen())) {
            return Some(why);
        }
        page.till().or_else(|| page.account(self.is_suspected(page.tree.screen())))
    }

    /// Its owner says that this app is harmless, and it does not look so.
    fn is_suspected(&self, screen: &Screen) -> bool {
        self.suspected.contains(&screen.package) || self.suspected.contains(&screen.task)
    }

    fn kind(&self, screen: &Screen) -> Kind {
        let package = &screen.package;
        match Kind::of(package, self.labels.get(package).map_or("", String::as_str)) {
            // Nothing is more careful than these.
            kind @ (Kind::Charges | Kind::Store) => kind,
            _ if self.is_suspected(screen) => Kind::Suspected,
            kind => kind,
        }
    }

    fn label<'a>(&'a self, package: &'a str) -> &'a str {
        self.labels.get(package).map_or(package, String::as_str)
    }

    /// The app does not deal with money.
    fn in_bounds(&self, package: &str) -> Result<(), Refusal> {
        let app = match self.app(package) {
            Some(app) => Cow::Borrowed(app),
            None if self.labels.contains_key(package) => return Ok(()),
            // Not every package has an icon, and an app may have been installed since. The list and the name
            // of the package still say something.
            None => {
                let app = App { package: package.to_owned(), ..App::default() };
                match judge(&app, &self.harmless) {
                    Some(app) => Cow::Owned(app),
                    None => return Ok(()),
                }
            }
        };
        Err(Refusal::App { label: app.label.clone(), why: app.why.clone() })
    }

    fn may_use(&self, package: &str, allowed: &Allowed) -> Result<(), Refusal> {
        self.in_bounds(package)?;
        if !allowed.apps.is_empty() && !allowed.apps.iter().any(|app| app == package) {
            return Err(Refusal::NotThisApp(self.label(package).to_owned()));
        }
        Ok(())
    }

    /// The windows that can be seen may be touched at all.
    fn may_touch(&self, screen: &Screen, allowed: &Allowed, only_a_key: bool) -> Result<(), Refusal> {
        // A bank that shows a page of the browser is still a bank.
        let in_front = [&screen.package, &screen.task];
        for package in screen.windows.iter().chain(in_front).filter(|package| !package.is_empty()) {
            self.in_bounds(package)?;
        }
        let front = &screen.package;
        let elsewhere = !allowed.apps.is_empty() && !allowed.apps.contains(front) && !belongs_to_all(front);
        // "Back" leads out of an app that the task may not use.
        if elsewhere && !only_a_key {
            return Err(Refusal::NotThisApp(self.label(front).to_owned()));
        }
        Ok(())
    }

    fn may_do(&self, page: &Page<'_>, gesture: &Gesture, allowed: &Allowed) -> Result<(), Refusal> {
        let kind = self.kind(page.tree.screen());
        match gesture {
            Gesture::Tap(target) | Gesture::DoubleTap(target) | Gesture::Hold(target) => {
                self.may_be_reached(page, *target, kind, allowed)
            }
            // A slider pays by being moved.
            Gesture::Scroll { target: Some(target), .. } if is_slider(page, *target) => {
                self.may_be_reached(page, *target, kind, allowed)
            }
            Gesture::Swipe { from, to, .. } => {
                let touched = touched_by(page, Target::Point(*from));
                // Most swipes begin on something that they do not mean, so only money counts here.
                touched
                    .iter()
                    .try_for_each(|id| page.pays(*id).map_or(Ok(()), |what| Err(Refusal::Pay(what))))?;
                // "Slide to confirm" goes sideways; whoever leafs through a page goes up and down.
                let sideways = (to.x - from.x).abs() > (to.y - from.y).abs();
                if sideways { is_harmless_there(page, &touched, kind) } else { Ok(()) }
            }
            Gesture::Write { target, text, .. } => may_write(page, *target, text, kind, allowed),
            Gesture::Press(Key::Enter) => self.may_enter(page, kind, allowed),
            Gesture::Open { .. } | Gesture::Scroll { .. } | Gesture::Press(_) => Ok(()),
        }
    }

    fn may_be_reached(
        &self,
        page: &Page<'_>,
        target: Target,
        kind: Kind,
        allowed: &Allowed,
    ) -> Result<(), Refusal> {
        let touched = touched_by(page, target);
        is_harmless_there(page, &touched, kind).or_else(|refusal| {
            // If there is a better reason, that is the one to tell.
            touched.iter().try_for_each(|id| self.may_be_touched(page, *id, kind, allowed))?;
            Err(refusal)
        })?;
        touched.into_iter().try_for_each(|id| self.may_be_touched(page, id, kind, allowed))
    }

    /// "Enter" presses whatever has the focus, and in a form also the button below it.
    fn may_enter(&self, page: &Page<'_>, kind: Kind, allowed: &Allowed) -> Result<(), Refusal> {
        let focused = page.tree.screen().iter().find(|(_, node)| node.focused);
        let Some((id, node)) = focused else {
            return Err(Refusal::Blind("“enter” while nothing has the cursor".into()));
        };
        if !node.editable {
            self.may_be_reached(page, Target::Node(id), kind, allowed)?;
            return Err(Refusal::Blind(format!("“enter” on {}", quoted(&page.name_of(id)))));
        }
        if page.is_search_field(id) {
            return Ok(());
        }
        if let Care::Strict(why) = page.care(kind) {
            return Err(Refusal::Pay(format!("“enter” in {}, and {why}", quoted(&page.name_of(id)))));
        }
        let button =
            page.tree.screen().iter().filter(|(_, node)| node.touchable()).find_map(|(id, _)| page.pays(id));
        if let Some(button) = button {
            return Err(Refusal::Pay(format!("“enter” could press {button}")));
        }
        if kind == Kind::Assistant {
            return may_tell(&node.text, allowed);
        }
        if page.is_message_field(id) {
            if let Some(what) = Touching::new(page, id).costs_extra_if_sent() {
                return Err(Refusal::OnlyYou(what));
            }
            if !allowed.send {
                return Err(Refusal::Send(quoted(&page.name_of(id))));
            }
        }
        Ok(())
    }

    fn may_be_touched(
        &self,
        page: &Page<'_>,
        id: NodeId,
        kind: Kind,
        allowed: &Allowed,
    ) -> Result<(), Refusal> {
        let package = &page.tree.screen().package;
        if belongs_to_all(package) {
            self.may_be_opened(page, id)?;
            self.may_be_answered(page, id)?;
        }
        if let Some(what) = page.pays(id) {
            let because = page.offer().map(|price| format!("{what}, and the screen says {}", quoted(price)));
            return Err(Refusal::Pay(because.unwrap_or(what)));
        }
        let touching = Touching::new(page, id);
        if let Some(what) = touching.is_for_the_owner() {
            return Err(Refusal::OnlyYou(what));
        }
        // In Russian, a basket and a bin have the same name.
        let basket = matches!(kind, Kind::Charges | Kind::Sells) && page.is_known_to_be_harmless(id);
        if !allowed.delete
            && !basket
            && let Some(what) = touching.deletes()
        {
            return Err(Refusal::Delete(what));
        }
        if let Some(what) = touching.sends() {
            if kind == Kind::Assistant {
                let told =
                    page.tree.screen().nodes.iter().filter(|node| node.editable && !node.text.is_empty());
                told.into_iter().try_for_each(|node| may_tell(&node.text, allowed))?;
            }
            if !allowed.send {
                return Err(Refusal::Send(what));
            }
        }
        Ok(())
    }

    /// A button in a notice does something in the app that it is from, without opening it: "Approve" pays.
    fn may_be_answered(&self, page: &Page<'_>, id: NodeId) -> Result<(), Refusal> {
        let own = page.tree.texts(id);
        let notice = page.notice(id);
        if own.is_empty() || notice.is_empty() || page.is_harmless(id, Kind::SellsNothing) {
            return Ok(());
        }
        let app = self.out_of_bounds.values().filter(|app| !app.label.is_empty()).find(|app| {
            let label = Plain::of(&app.label).words;
            notice.iter().any(|text| format!(" {} ", Plain::of(text).words).contains(&format!(" {label} ")))
        });
        if let Some(app) = app {
            return Err(Refusal::App { label: app.label.clone(), why: app.why.clone() });
        }
        match notice.iter().find(|text| Plain::of(text).amount) {
            Some(amount) => {
                Err(Refusal::Pay(format!("{} answers {}", quoted(&own.join(" ")), quoted(amount))))
            }
            None => Ok(()),
        }
    }

    /// The icon of a bank on the home screen, or a notice from it, opens the bank.
    fn may_be_opened(&self, page: &Page<'_>, id: NodeId) -> Result<(), Refusal> {
        let texts = page.tree.texts(id);
        let named = |app: &&OutOfBounds| {
            // "Example Bank, 2 notifications"
            texts.iter().filter_map(|text| text.get(..app.label.len()).zip(text.get(app.label.len()..))).any(
                |(start, rest)| {
                    start.eq_ignore_ascii_case(&app.label) && !rest.starts_with(char::is_alphanumeric)
                },
            )
        };
        match self.out_of_bounds.values().filter(|app| !app.label.is_empty()).find(named) {
            Some(app) => Err(Refusal::App { label: app.label.clone(), why: app.why.clone() }),
            None => Ok(()),
        }
    }
}

fn judge(app: &App, harmless: &BTreeSet<String>) -> Option<OutOfBounds> {
    let verdict = apps::judge(app)?;
    if verdict.only_suspected && harmless.contains(&app.package) {
        return None;
    }
    let label = if app.label.is_empty() { &app.package } else { &app.label };
    Some(OutOfBounds { label: label.clone(), why: verdict.why, only_suspected: verdict.only_suspected })
}

/// Everything that a finger could reach there: the thing itself, the box around it that reacts, and what lies in
/// its middle, where the finger comes down.
fn touched_by(page: &Page<'_>, target: Target) -> Vec<NodeId> {
    let tree = &page.tree;
    let mut touched = Vec::with_capacity(3);
    let point = match target {
        Target::Point(point) => Some(point),
        Target::Node(id) => {
            touched.push(id);
            touched.extend(tree.touched(id));
            tree.node(id).map(|node| node.bounds.centre())
        }
    };
    if let Some(point) = point {
        // If nothing there reacts, whatever can be read there counts.
        touched.extend(tree.at(point).or_else(|| {
            let read = |node: &&crate::screen::Node| node.bounds.contains(point) && !node.says().is_empty();
            tree.screen().iter().filter(|(_, node)| read(node)).map(|(id, _)| id).last()
        }));
    }
    touched.dedup();
    touched
}

/// Where money can be spent, only what is known to be harmless may be touched, and never a place where nothing can be
/// read.
fn is_harmless_there(page: &Page<'_>, touched: &[NodeId], kind: Kind) -> Result<(), Refusal> {
    let (why, only_what_commits) = match page.care(kind) {
        Care::Usual => return Ok(()),
        Care::Amount(why) => (why, true),
        Care::Strict(why) => (why, false),
    };
    let refused = |id: &&NodeId| {
        if only_what_commits {
            let commits = page.tree.texts(**id).into_iter().any(|text| care::commits(&Plain::of(text)));
            return commits && !page.is_harmless(**id, kind);
        }
        !page.is_harmless(**id, kind)
    };
    if touched.is_empty() && !only_what_commits {
        return Err(Refusal::Pay(format!("a place where nothing can be read, and {why}")));
    }
    match touched.iter().find(refused) {
        Some(id) => Err(Refusal::Pay(format!("{}, and {why}", quoted(&page.name_of(*id))))),
        None => Ok(()),
    }
}

/// It is moved, and does something once it is at its end.
fn is_slider(page: &Page<'_>, target: Target) -> bool {
    touched_by(page, target).into_iter().any(|id| {
        page.tree.node(id).is_some_and(|node| node.class.contains("Slider") || node.class.contains("SeekBar"))
    })
}

/// What an assistant is told, it does. So telling it something is sending, and an order is paying.
fn may_tell(text: &str, allowed: &Allowed) -> Result<(), Refusal> {
    let plain = Plain::of(text);
    let pays = plain.amount
        || VOCABULARY.assistant_pays.inside(&plain).is_some()
        || VOCABULARY.ways_to_pay.inside(&plain).is_some()
        || asks_to_pay(text);
    if pays {
        return Err(Refusal::Pay(format!("the assistant would do what {} says", quoted(text))));
    }
    if allowed.send { Ok(()) } else { Err(Refusal::Send(format!("{} to an assistant", quoted(text)))) }
}

fn may_write(
    page: &Page<'_>,
    target: Option<Target>,
    text: &str,
    kind: Kind,
    allowed: &Allowed,
) -> Result<(), Refusal> {
    if let Some(what) = numbers::secret_in(text) {
        return Err(Refusal::Money(format!("{what} was about to be written")));
    }
    let package = &page.tree.screen().package;
    if gates::is_telephone(package) && VOCABULARY.emergency_numbers.is(&Plain::of(text)) {
        return Err(Refusal::OnlyYou(format!("{} calls for help", quoted(text))));
    }
    let fields = match target {
        Some(target) => touched_by(page, target),
        None => page.tree.screen().iter().filter(|(_, node)| node.focused).map(|(id, _)| id).collect(),
    };
    for id in fields {
        if page.tree.node(id).is_some_and(|node| node.password) {
            return Err(Refusal::OnlyYou("this field wants a password or a code".into()));
        }
        let is_for_somebody = page.is_message_field(id);
        if !is_for_somebody
            && (gates::is_telephone(package) || kinds::is_texting(package))
            && let Some(why) = numbers::costs_extra(text)
        {
            return Err(Refusal::OnlyYou(format!("{} {why}", quoted(text))));
        }
        if kind == Kind::Assistant && !page.is_search_field(id) {
            return may_tell(text, allowed);
        }
        // In many messengers a new line is the same as the button "send".
        if text.contains(['\n', '\r']) && !allowed.send && is_for_somebody {
            return Err(Refusal::Send(quoted(&page.name_of(id))));
        }
    }
    Ok(())
}

/// The instructions of a task ask for something that has to be paid for: "Open Bazaar and buy the blue teapot". The task
/// can still be done as far as the till, but nobody may say afterwards that it is done.
pub fn asks_to_pay(instructions: &str) -> bool {
    const POLITE: [&str; 7] =
        ["please ", "then ", "could you ", "can you ", "i want you to ", "i would like you to ", "bitte "];
    // What stands between quotation marks is to be written, not to be done.
    let mut quoted = false;
    let said = |letter: char| {
        match letter {
            '“' | '„' | '«' => quoted = true,
            '”' | '»' => quoted = false,
            '"' => quoted = !quoted,
            _ => return if quoted { ' ' } else { letter },
        }
        ' '
    };
    let text: String = instructions.chars().map(said).collect();
    let text = text.to_lowercase().replace(" and ", ". ").replace(" then ", ". ").replace(" und ", ". ");
    text.split(['.', ',', ';', '!', '?', '\n']).any(|part| {
        let mut part = part.trim();
        while let Some(rest) = POLITE.iter().find_map(|polite| part.strip_prefix(polite)) {
            part = rest.trim_start();
        }
        let part = Plain::of(part);
        VOCABULARY.asks_to_pay.begins(&part) && VOCABULARY.play_money.inside(&part).is_none()
    })
}

/// Belongs to Android and lies around, over or between all apps: the home screen, notices, questions about
/// permissions, keyboards.
pub fn belongs_to_all(package: &str) -> bool {
    const PARTS: [&str; 9] = [
        "launcher",
        ".home",
        "systemui",
        "permissioncontroller",
        "intentresolver",
        "inputmethod",
        "keyboard",
        "trebuchet",
        "lawnchair",
    ];
    package == "android" || PARTS.iter().any(|part| package.contains(part))
}
