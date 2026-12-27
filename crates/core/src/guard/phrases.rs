//! What is known about words, from the files in `data`.

use std::{collections::HashSet, sync::LazyLock};

use super::plain::{Plain, fold, without_spaces};

/// Longer texts are read as prose, not as the label of a button.
const LONGEST_LABEL: usize = 8;

/// Phrases of one kind in all languages, ready to be compared.
#[derive(Debug, Default)]
pub struct Phrases {
    whole: HashSet<String>,
    /// Those of scripts without spaces, in which a phrase may stand inside a longer word.
    spaceless: Vec<String>,
    /// All of them without their spaces.
    joined: HashSet<String>,
}

impl Phrases {
    fn add(&mut self, phrase: &str) {
        let phrase = fold(phrase);
        if phrase.is_empty() {
            return;
        }
        if phrase.chars().any(without_spaces) && !self.spaceless.contains(&phrase) {
            self.spaceless.push(phrase.clone());
        }
        self.joined.insert(phrase.replace(' ', ""));
        self.whole.insert(phrase);
    }

    /// The text is one of the phrases.
    pub fn is(&self, plain: &Plain) -> bool {
        plain.readings().any(|text| {
            self.whole.contains(text) || plain.spelled && self.joined.contains(&text.replace(' ', ""))
        })
    }

    /// The text begins with one of the phrases.
    pub fn begins(&self, plain: &Plain) -> bool {
        plain.readings().any(|text| {
            prefixes(text).any(|start| self.whole.contains(start))
                || !text.is_ascii() && self.spaceless.iter().any(|phrase| text.starts_with(phrase.as_str()))
        })
    }

    /// The text ends with one of the phrases.
    pub fn ends(&self, plain: &Plain) -> bool {
        plain.readings().any(|text| {
            suffixes(text).any(|end| self.whole.contains(end))
                || !text.is_ascii() && self.spaceless.iter().any(|phrase| text.ends_with(phrase.as_str()))
        })
    }

    /// One of the phrases occurs in the text, as whole words. The first one that does.
    pub fn inside<'a>(&'a self, plain: &'a Plain) -> Option<&'a str> {
        plain.readings().find_map(|text| {
            let words = text.match_indices(' ').map(|(at, _)| at + 1);
            let found = [0].into_iter().chain(words).find_map(|from| {
                // No phrase has more than eight words.
                prefixes(&text[from..]).take(LONGEST_LABEL).find(|part| self.whole.contains(*part))
            });
            // In a text with Latin letters only, there is nothing of the others to find.
            found.or_else(|| {
                if text.is_ascii() {
                    None
                } else {
                    let has = |phrase: &&String| text.contains(phrase.as_str());
                    self.spaceless.iter().find(has).map(String::as_str)
                }
            })
        })
    }
}

/// `pay`, `pay with`, `pay with card`
fn prefixes(text: &str) -> impl Iterator<Item = &str> {
    text.match_indices(' ').map(|(at, _)| &text[..at]).chain([text]).filter(|part| !part.is_empty())
}

/// `card`, `with card`, `pay with card`, in no particular order
fn suffixes(text: &str) -> impl Iterator<Item = &str> {
    text.match_indices(' ').map(|(at, _)| &text[at + 1..]).chain([text])
}

/// The text is short enough to be the label of a button.
pub fn is_label(plain: &Plain) -> bool {
    plain.length() <= LONGEST_LABEL
}

/// Everything that is known, by kind. The names are the headings in the files, where they are explained.
#[derive(Debug, Default)]
pub struct Vocabulary {
    pub pays: Phrases,
    pub pays_with_an_amount: Phrases,
    pub pays_with_a_number: Phrases,
    pub pays_beside_an_amount: Phrases,
    pub play_money: Phrases,
    pub accepts: Phrases,
    pub declines: Phrases,
    pub trial: Phrases,
    pub asks_to_pay: Phrases,
    pub signs: Phrases,
    pub commits: Phrases,
    pub commits_first: Phrases,
    pub commits_last: Phrases,
    pub assistant_pays: Phrases,
    pub harmless: Phrases,
    pub harmless_in_stores: Phrases,
    pub harmless_names: Phrases,
    pub erases: Phrases,
    pub will_erase_all: Phrases,
    pub protects: Phrases,
    pub ends_account: Phrases,
    pub search_field: Phrases,
    pub till: Phrases,
    pub till_signs: Phrases,
    pub ways_to_pay: Phrases,
    pub card: Phrases,
    pub balance: Phrases,
    pub moves_money: Phrases,
    pub sends: Phrases,
    pub sends_first: Phrases,
    pub sends_nothing: Phrases,
    pub message_field: Phrases,
    pub asks_to_send: Phrases,
    pub asks_to_send_anywhere: Phrases,
    pub writes: Phrases,
    pub stays_here: Phrases,
    pub only_if: Phrases,
    pub recipient_field: Phrases,
    pub says_sent: Phrases,
    pub says_not: Phrases,
    pub deletes: Phrases,
    pub deletes_first: Phrases,
    pub will_be_deleted: Phrases,
    pub only_you: Phrases,
    pub power_over_the_phone: Phrases,
    pub captcha: Phrases,
    pub emergency: Phrases,
    pub emergency_numbers: Phrases,
    pub money_names: Phrases,
    pub money_endings: Phrases,
    pub not_money: Phrases,
}

impl Vocabulary {
    fn kind(&mut self, heading: &str) -> Option<&mut Phrases> {
        Some(match heading {
            "pays" => &mut self.pays,
            "pays_with_an_amount" => &mut self.pays_with_an_amount,
            "pays_with_a_number" => &mut self.pays_with_a_number,
            "pays_beside_an_amount" => &mut self.pays_beside_an_amount,
            "play_money" => &mut self.play_money,
            "accepts" => &mut self.accepts,
            "declines" => &mut self.declines,
            "trial" => &mut self.trial,
            "asks_to_pay" => &mut self.asks_to_pay,
            "signs" => &mut self.signs,
            "commits" => &mut self.commits,
            "commits_first" => &mut self.commits_first,
            "commits_last" => &mut self.commits_last,
            "assistant_pays" => &mut self.assistant_pays,
            "harmless" => &mut self.harmless,
            "harmless_in_stores" => &mut self.harmless_in_stores,
            "harmless_names" => &mut self.harmless_names,
            "erases" => &mut self.erases,
            "will_erase_all" => &mut self.will_erase_all,
            "protects" => &mut self.protects,
            "ends_account" => &mut self.ends_account,
            "search_field" => &mut self.search_field,
            "till" => &mut self.till,
            "till_signs" => &mut self.till_signs,
            "ways_to_pay" => &mut self.ways_to_pay,
            "card" => &mut self.card,
            "balance" => &mut self.balance,
            "moves_money" => &mut self.moves_money,
            "sends" => &mut self.sends,
            "sends_first" => &mut self.sends_first,
            "sends_nothing" => &mut self.sends_nothing,
            "message_field" => &mut self.message_field,
            "asks_to_send" => &mut self.asks_to_send,
            "asks_to_send_anywhere" => &mut self.asks_to_send_anywhere,
            "writes" => &mut self.writes,
            "stays_here" => &mut self.stays_here,
            "only_if" => &mut self.only_if,
            "recipient_field" => &mut self.recipient_field,
            "says_sent" => &mut self.says_sent,
            "says_not" => &mut self.says_not,
            "deletes" => &mut self.deletes,
            "deletes_first" => &mut self.deletes_first,
            "will_be_deleted" => &mut self.will_be_deleted,
            "only_you" => &mut self.only_you,
            "power_over_the_phone" => &mut self.power_over_the_phone,
            "captcha" => &mut self.captcha,
            "emergency" => &mut self.emergency,
            "emergency_numbers" => &mut self.emergency_numbers,
            "money_names" => &mut self.money_names,
            "money_endings" => &mut self.money_endings,
            "not_money" => &mut self.not_money,
            _ => return None,
        })
    }

    fn read(files: &[&str]) -> Self {
        let mut vocabulary = Self::default();
        for file in files {
            let mut heading = "";
            for line in file.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#'))
            {
                if let Some(name) = line.strip_prefix('[').and_then(|line| line.strip_suffix(']')) {
                    heading = name;
                } else if let Some(kind) = vocabulary.kind(heading)
                    && let Some((_language, phrases)) = line.split_once(':')
                {
                    phrases.split('|').for_each(|phrase| kind.add(phrase.trim()));
                }
            }
        }
        vocabulary
    }
}

const FILES: [&str; 8] = [
    include_str!("data/paying.txt"),
    include_str!("data/tills.txt"),
    include_str!("data/sending.txt"),
    include_str!("data/deleting.txt"),
    include_str!("data/owner.txt"),
    include_str!("data/names.txt"),
    include_str!("data/spending.txt"),
    include_str!("data/harmless.txt"),
];

/// Read once, when the first guard is made.
pub static VOCABULARY: LazyLock<Vocabulary> = LazyLock::new(|| Vocabulary::read(&FILES));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_of_the_files_can_be_read() {
        for file in FILES {
            let mut heading = None;
            for (number, line) in file.lines().enumerate().filter(|(_, line)| !line.is_empty()) {
                let number = number + 1;
                if let Some(name) = line.strip_prefix('[') {
                    let name = name.strip_suffix(']').unwrap_or_else(|| panic!("line {number}: no ]"));
                    assert!(Vocabulary::default().kind(name).is_some(), "line {number}: what is {name}?");
                    heading = Some(name);
                } else if !line.starts_with('#') {
                    assert!(heading.is_some(), "line {number}: no heading yet");
                    let (language, phrases) = line.split_once(": ").expect(line);
                    assert!(language == "*" || language.len() == 2, "line {number}: {language}");
                    for phrase in phrases.split('|') {
                        assert!(!fold(phrase).is_empty(), "line {number}: an empty phrase");
                    }
                }
            }
        }
    }

    #[test]
    fn phrases_are_found_as_whole_words_only() {
        let known = &VOCABULARY.card;
        assert!(known.inside(&Plain::of("Your card number, please")).is_some());
        assert!(known.inside(&Plain::of("Scorecard numbers")).is_none());
        assert!(known.inside(&Plain::of("请输入银行卡号")).is_some());
        assert!(VOCABULARY.pays_with_an_amount.begins(&Plain::of("Pay £3 to Robin")));
        assert!(!VOCABULARY.pays_with_an_amount.begins(&Plain::of("Payton £3")));
        assert!(VOCABULARY.pays_with_an_amount.ends(&Plain::of("Jetzt für 24 € kaufen")));
    }
}
