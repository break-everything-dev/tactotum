//! What no task may touch: money, always, and whatever the owner adds.

use serde::Serialize;
use tactotum_core::settings::Settings;
use tactotum_protocol::AppCard;

use super::settings::Choice;

/// What no task may touch.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Bounds {
    /// Known to deal with money, or named by the owner.
    pub apps: Vec<Bound>,
    /// Those that could be added.
    pub others: Vec<Choice>,
}

/// An app that is out of bounds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Bound {
    pub key: String,
    pub label: String,
    pub why: String,
    /// `none`, `harmless` (only suspected), or `remove` (the owner has added it), or `suspect` (declared harmless).
    pub act: &'static str,
}

/// The apps that are out of bounds, and those that could be.
pub fn bounds(settings: &Settings, apps: &[AppCard]) -> Bounds {
    let label = |card: &AppCard| {
        if card.app.label.is_empty() { card.app.package.clone() } else { card.app.label.clone() }
    };
    let mut rows = Vec::new();
    let mut others = Vec::new();
    for card in apps {
        let package = &card.app.package;
        let mine = settings.out_of_bounds.contains(package);
        let harmless = settings.harmless.contains(package);
        let (why, act) = match &card.out_of_bounds {
            _ if mine => ("You do not want it to be touched.".to_owned(), "remove"),
            Some(why) if card.only_suspected => (format!("{why} It is only suspected."), "harmless"),
            Some(why) => (why.clone(), "none"),
            None if harmless => ("You have said that it has nothing to do with money.".to_owned(), "suspect"),
            None => {
                others.push(Choice { key: package.clone(), words: label(card) });
                continue;
            }
        };
        rows.push(Bound { key: package.clone(), label: label(card), why, act });
    }
    // The owner's own rules hold even while the phone is away.
    for package in
        settings.out_of_bounds.iter().filter(|package| !apps.iter().any(|card| card.app.package == **package))
    {
        let why = "You do not want it to be touched.".to_owned();
        rows.push(Bound { key: package.clone(), label: package.clone(), why, act: "remove" });
    }
    rows.sort_by_key(|row| (row.act == "suspect", row.label.to_lowercase()));
    others.sort_by_key(|one| one.words.to_lowercase());
    Bounds { apps: rows, others }
}

/// Puts an app out of bounds, or takes that back; declares a suspected one harmless, or takes that back.
pub fn bound(settings: &mut Settings, package: &str, act: &str) {
    let list =
        if matches!(act, "add" | "remove") { &mut settings.out_of_bounds } else { &mut settings.harmless };
    list.retain(|other| other != package);
    if matches!(act, "add" | "harmless") {
        list.push(package.to_owned());
    }
}

#[cfg(test)]
mod tests {
    use tactotum_core::phone::App;

    use super::*;

    #[test]
    fn only_a_suspicion_can_be_taken_back() {
        let card = |package: &str, why: Option<&str>, only_suspected| AppCard {
            app: App { package: package.into(), ..App::default() },
            out_of_bounds: why.map(Into::into),
            only_suspected,
        };
        let apps = [
            card("bank", Some("It is a bank."), false),
            card("coins", Some("Its name."), true),
            card("chess", None, false),
        ];
        let mut settings = Settings::default();
        bound(&mut settings, "chess", "add");
        let acts = |settings: &Settings| {
            bounds(settings, &apps).apps.into_iter().map(|row| (row.key, row.act)).collect::<Vec<_>>()
        };
        assert_eq!(
            acts(&settings),
            [("bank".into(), "none"), ("chess".into(), "remove"), ("coins".into(), "harmless")]
        );
        bound(&mut settings, "chess", "remove");
        assert_eq!(bounds(&settings, &apps).others[0].key, "chess");
    }
}
