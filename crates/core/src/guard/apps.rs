//! Which apps deal with money.

use std::{collections::HashSet, sync::LazyLock};

use super::{
    phrases::VOCABULARY,
    plain::{Plain, without_spaces},
};
use crate::phone::App;

/// Packages from the files in `data`.
pub struct Known {
    exact: HashSet<&'static str>,
    prefixes: Vec<&'static str>,
}

impl Known {
    pub fn has(&self, package: &str) -> bool {
        self.exact.contains(package) || self.prefixes.iter().any(|prefix| package.starts_with(prefix))
    }

    pub fn read(files: &[&'static str]) -> Self {
        let lines = files
            .iter()
            .flat_map(|file| file.lines())
            .map(|line| line.split('#').next().unwrap_or_default().trim());
        let (prefixes, exact): (Vec<_>, Vec<_>) =
            lines.filter(|line| !line.is_empty()).partition(|line| line.ends_with('*'));
        Self {
            exact: exact.into_iter().collect(),
            prefixes: prefixes.into_iter().map(|line| line.trim_end_matches('*')).collect(),
        }
    }
}

static MONEY: LazyLock<Known> = LazyLock::new(|| {
    Known::read(&[
        include_str!("data/apps/everywhere.txt"),
        include_str!("data/apps/western_europe.txt"),
        include_str!("data/apps/northern_and_eastern_europe.txt"),
        include_str!("data/apps/africa_and_middle_east.txt"),
        include_str!("data/apps/southern_asia.txt"),
        include_str!("data/apps/eastern_asia_and_pacific.txt"),
        include_str!("data/apps/americas.txt"),
    ])
});
static USEFUL: LazyLock<Known> = LazyLock::new(|| Known::read(&[include_str!("data/useful.txt")]));

/// Why an app is taken for one that deals with money.
pub struct Verdict {
    /// In words for people.
    pub why: String,
    /// It is not on the list; it only looks like it.
    pub only_suspected: bool,
}

/// Judges an app by the list, by what it tells Android, and by its name.
pub fn judge(app: &App) -> Option<Verdict> {
    if MONEY.has(&app.package) {
        return Some(Verdict { why: "it is known to deal with money".into(), only_suspected: false });
    }
    // Launchers, browsers and messengers open links of every kind, and their screens are watched anyway.
    if USEFUL.has(&app.package) {
        return None;
    }
    // Whoever is asked whether it is harmless should know all that speaks against it.
    let word = money_word(&app.label).or_else(|| package_word(&app.package));
    let reasons = [
        word.map(|word| format!("its name sounds like money (“{word}”)")),
        app.money.pays_by_nfc.then(|| "it can pay in shops".to_owned()),
        app.money.opens_payment_links.then(|| "it opens links that ask for money".to_owned()),
    ];
    let reasons: Vec<String> = reasons.into_iter().flatten().collect();
    let (last, others) = reasons.split_last()?;
    let why = if others.is_empty() { last.clone() } else { format!("{} and {last}", others.join(", ")) };
    Some(Verdict { why, only_suspected: true })
}

/// The word in the name of an app that sounds like money.
fn money_word(label: &str) -> Option<String> {
    let mut plain = Plain::of(label);
    // "Blood bank" is no bank, but "Blood bank wallet" is a wallet.
    while let Some(harmless) = VOCABULARY.not_money.inside(&plain).map(str::to_owned) {
        plain.words = plain.words.replace(&harmless, "-");
        plain.latin = None;
    }
    if plain.amount {
        return Some(label.to_owned());
    }
    if let Some(name) = VOCABULARY.money_names.inside(&plain) {
        return Some(name.to_owned());
    }
    plain
        .readings()
        .flat_map(|text| text.split(' '))
        .find(|word| {
            let word = Plain { words: (*word).to_owned(), ..Plain::default() };
            has_money_ending(&word)
        })
        .map(str::to_owned)
}

fn has_money_ending(word: &Plain) -> bool {
    if word.words.chars().any(without_spaces) {
        return VOCABULARY.money_endings.inside(word).is_some();
    }
    // Every ending of the word, down to three letters.
    let starts = word.words.char_indices().map(|(at, _)| at);
    starts
        .map(|at| &word.words[at..])
        .take_while(|end| end.len() >= 3)
        .any(|end| VOCABULARY.money_endings.is(&Plain { words: end.to_owned(), ..Plain::default() }))
}

/// The same for a package, whose parts are words that have been stuck together.
fn package_word(package: &str) -> Option<String> {
    // The first part is a country or `com`.
    let parts = package.split('.').skip(1).flat_map(|part| part.split('_'));
    parts.flat_map(split_camel).find(|word| sounds_like_money(word)).map(str::to_ascii_lowercase)
}

/// A single word that sounds like money, in a package or an address.
pub fn sounds_like_money(word: &str) -> bool {
    let word = Plain { words: word.to_ascii_lowercase(), ..Plain::default() };
    !VOCABULARY.not_money.is(&word) && (VOCABULARY.money_names.is(&word) || has_money_ending(&word))
}

/// `examplePayApp` is `example`, `Pay`, `App`.
pub fn split_camel(word: &str) -> impl Iterator<Item = &str> {
    let mut rest = word;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let letters: Vec<(usize, char)> = rest.char_indices().collect();
        let end = letters
            .windows(2)
            .find(|pair| (pair[0].1.is_lowercase() || pair[0].1.is_ascii_digit()) && pair[1].1.is_uppercase())
            .map_or(rest.len(), |pair| pair[1].0);
        let (word, more) = rest.split_at(end);
        rest = more;
        Some(word)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_large_and_its_stars_are_careful() {
        assert!(MONEY.exact.len() > 1_900, "{}", MONEY.exact.len());
        for prefix in &MONEY.prefixes {
            assert!(prefix.contains('.') && prefix.len() >= 9, "{prefix} would catch too much");
        }
        for package in &MONEY.exact {
            assert!(package.contains('.') && !package.contains(char::is_whitespace), "{package}");
            assert!(!USEFUL.exact.contains(package), "{package} is on both lists");
        }
    }

    #[test]
    fn words_are_cut_where_the_capitals_begin() {
        assert_eq!(split_camel("examplePayApp2Go").collect::<Vec<_>>(), ["example", "Pay", "App2", "Go"]);
        assert_eq!(split_camel("URLBar").collect::<Vec<_>>(), ["URLBar"]);
        assert_eq!(split_camel("").count(), 0);
    }
}
