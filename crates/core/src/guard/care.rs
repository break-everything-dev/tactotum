//! How careful to be on a screen, and what is harmless where money can be spent.
//!
//! Elsewhere the guard refuses what it recognises. Here it is the other way round: as soon as a screen shows that
//! something could be paid, whatever is not known to be harmless is refused. No list of words can hold everything that
//! pays in every app and language, and a button that is refused for nothing costs less than one that is not.

use super::{
    hosts::{self, Address},
    kinds::Kind,
    numbers,
    page::{Page, split_name},
    phrases::VOCABULARY,
    plain::Plain,
};
use crate::{
    screen::{Node, NodeId},
    words::quoted,
};

/// How careful to be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Care {
    /// Nothing here speaks of money.
    Usual,
    /// There is an amount, and nothing that says how or whom one would pay. What commits to something is refused.
    Amount(String),
    /// Money can be spent here, because of this. What is not known to be harmless is refused.
    Strict(String),
}

/// Signs on screens are short. Longer texts are read as prose, which may speak of anything.
const LONGEST_SIGN: usize = 8;
/// "Up to €100.00 will be reserved on your card" has the amount in it, so it is about money however long it is.
const LONGEST_SENTENCE: usize = 20;

impl Page<'_> {
    /// How careful to be on this screen in such an app.
    pub fn care(&self, kind: Kind) -> Care {
        if matches!(kind, Kind::Charges | Kind::Store) {
            return Care::Strict("this app can charge its owner at once".into());
        }
        if kind == Kind::Suspected {
            return Care::Strict(
                "this app looks like one for money, although you have said that it is none".into(),
            );
        }
        if let Address::Spends(why) = hosts::judge(self, kind) {
            return Care::Strict(why);
        }
        if let Some(card) = self.stored_card() {
            return Care::Strict(format!("the screen shows {}", quoted(card)));
        }
        let Some(amount) = self.amount() else {
            // "Total 24.00": the currency goes without saying, but only beside something that speaks of paying.
            let bare = self.texts().map(|(_, text, _)| text).find(|text| is_bare_price(text));
            return match bare.zip(self.sign()) {
                Some((price, sign)) => {
                    Care::Strict(format!("the screen says {} and {}", quoted(sign), quoted(price)))
                }
                None if kind == Kind::Sells => Care::Amount("this app sells something".into()),
                None => Care::Usual,
            };
        };
        let screen_says = format!("the screen says {}", quoted(amount));
        match kind {
            Kind::SellsNothing => return Care::Amount(screen_says),
            Kind::Talk if self.has_message_field() => return Care::Amount(screen_says),
            Kind::Sells => return Care::Strict(screen_says),
            _ => {}
        }
        if let Some(price) = self.recurring() {
            return Care::Strict(format!("the screen says {}", quoted(price)));
        }
        match self.sign().or_else(|| self.price_tag()) {
            Some(sign) if sign == amount => Care::Strict(screen_says),
            Some(sign) => Care::Strict(format!("{screen_says} and {}", quoted(sign))),
            None => Care::Amount(screen_says),
        }
    }

    /// An amount that stands by itself, with a few words at most: "Escrow $400.00". In a sentence, or in a line of a list,
    /// it may be there for many reasons; like this, it is what the page is about.
    fn price_tag(&self) -> Option<&str> {
        self.texts()
            .find(|(id, _, plain)| plain.amount && plain.length() <= 5 && self.tree.touched(*id).is_none())
            .map(|(_, text, _)| text)
    }

    /// The last digits of a card, or the number of an account: `Visa •••• 1111`.
    fn stored_card(&self) -> Option<&str> {
        self.texts().map(|(_, text, _)| text).find(|text| {
            text.chars().count() <= 80 && (shows_last_digits(text) || numbers::secret_in(text).is_some())
        })
    }

    /// Something that says how, how much or whom one would pay.
    fn sign(&self) -> Option<&str> {
        self.texts().find_map(|(id, text, plain)| {
            let length = plain.length();
            let way = || length <= 6 && VOCABULARY.ways_to_pay.inside(plain).is_some();
            let longest = if plain.amount { LONGEST_SENTENCE } else { LONGEST_SIGN };
            let label =
                || length <= longest && !self.is_on_a_button(id) && VOCABULARY.signs.inside(plain).is_some();
            (way() || label()).then_some(text)
        })
    }

    /// The text belongs to something small that reacts, and not to a box that holds half the page.
    fn is_on_a_button(&self, id: NodeId) -> bool {
        self.tree.touched(id).is_some_and(|button| self.tree.texts(button).len() <= 4)
    }

    /// Somebody can be written to on this page.
    fn has_message_field(&self) -> bool {
        self.tree.screen().iter().any(|(id, node)| node.editable && self.is_message_field(id))
    }

    /// It says something that is harmless in every app, in a language that we know.
    pub fn is_known_to_be_harmless(&self, id: NodeId) -> bool {
        self.tree
            .texts(id)
            .first()
            .is_some_and(|text| VOCABULARY.harmless.is(&without_numbers(&Plain::of(text))))
    }

    /// Touching this can neither pay for anything nor agree to anything, as far as anybody can know.
    pub fn is_harmless(&self, id: NodeId, kind: Kind) -> bool {
        let Some(node) = self.tree.node(id) else { return false };
        // A field only takes the cursor. What may be written into it is another question.
        if node.editable {
            return true;
        }
        let mut texts = self.tree.texts(id);
        if texts.is_empty() && !node.checkable {
            let name = split_name(node.short_name());
            return VOCABULARY.harmless_names.inside(&name).is_some() && !commits(&name);
        }
        if texts.is_empty() {
            texts = self.tree.beside(id);
        }
        let texts: Vec<Plain> = texts.into_iter().map(Plain::of).collect();
        let Some(first) = texts.first() else { return false };
        let is_known = |plain: &Plain| {
            let plain = without_numbers(plain);
            VOCABULARY.harmless.is(&plain) || kind == Kind::Store && VOCABULARY.harmless_in_stores.is(&plain)
        };
        if is_known(first) {
            // "Basket, 2 things", but not "Details, pay now".
            return !texts[1..].iter().any(commits);
        }
        if texts.iter().any(|text| commits(text) || VOCABULARY.ways_to_pay.inside(text).is_some()) {
            return false;
        }
        if node.checkable {
            // In the settings of an app, a switch is harmless. Beside a price or a card, it may agree to be charged.
            let about_money =
                self.amount().is_some() || self.stored_card().is_some() || self.sign().is_some();
            return !about_money && !texts.iter().any(|text| VOCABULARY.signs.inside(text).is_some());
        }
        self.is_tab(id, first) || self.is_line_of_a_list(id, node, &texts)
    }

    /// One of several, of which one is open.
    fn is_tab(&self, id: NodeId, label: &Plain) -> bool {
        let Some(node) = self.tree.node(id) else { return false };
        let nodes = &self.tree.screen().nodes;
        let open_beside = || {
            node.parent.is_some() && nodes.iter().any(|other| other.selected && other.parent == node.parent)
        };
        !label.amount && label.length() <= 3 && (node.selected || open_beside())
    }

    /// One of several lines that look alike and lead to a page of their own. A button does not have several texts, and
    /// where a price is among them, others have to stand beside it: a single line with a price may be the button that
    /// pays it.
    fn is_line_of_a_list(&self, id: NodeId, node: &Node, texts: &[Plain]) -> bool {
        if node.class.ends_with("Button") {
            return false;
        }
        let width = |node: &Node| node.bounds.right - node.bounds.left;
        let alike = |other: &Node| {
            other.touchable()
                && other.class == node.class
                && other.name == node.name
                && (other.parent == node.parent || (width(other) - width(node)).abs() * 20 <= width(node))
        };
        let others = || {
            self.tree.screen().iter().filter(|(other, node)| *other != id && alike(node)).map(|(id, _)| id)
        };
        let has_price = texts.iter().any(|text| text.amount);
        let beside = match (texts.len(), has_price) {
            (0 | 1, _) => {
                let scrolls =
                    self.tree.around(id).any(|id| self.tree.node(id).is_some_and(|node| node.scrollable));
                return scrolls && !has_price && others().take(4).count() == 4;
            }
            (2, true) => 2,
            (2, false) | (_, true) => 1,
            (_, false) => 0,
        };
        others().filter(|other| self.tree.texts(*other).len() >= 2).take(beside).count() == beside
    }
}

/// Whoever touches a button that says this commits to something, or pays.
pub fn commits(plain: &Plain) -> bool {
    let words = plain.length();
    VOCABULARY.pays.is(plain)
        || VOCABULARY.commits.is(plain)
        || words <= 8 && VOCABULARY.commits_first.begins(plain)
        || words <= 5 && VOCABULARY.commits_last.ends(plain)
        || plain.amount && words <= 7 && VOCABULARY.pays_with_an_amount.begins(plain)
}

/// `24.00` or `1.250,00`, perhaps with words around it.
fn is_bare_price(text: &str) -> bool {
    text.chars().count() <= 40
        && text.split_whitespace().any(|word| {
            let word = word.trim_end_matches(['.', ',', ':', ')']).trim_start_matches('(');
            word.rsplit_once(['.', ',']).is_some_and(|(whole, cents)| {
                cents.len() == 2
                    && cents.bytes().all(|digit| digit.is_ascii_digit())
                    && !whole.is_empty()
                    && whole.bytes().all(|digit| digit.is_ascii_digit() || matches!(digit, b'.' | b','))
            })
        })
}

/// `basket 2` is a basket.
fn without_numbers(plain: &Plain) -> Plain {
    let is_word = |word: &&str| !word.chars().all(|letter| letter.is_ascii_digit());
    let rid = |text: &str| text.split(' ').filter(is_word).collect::<Vec<_>>().join(" ");
    Plain { words: rid(&plain.words), latin: plain.latin.as_deref().map(rid), ..Plain::default() }
}

/// `•••• 1234`, `**1234` or `x-1234`: what is left of the number of a card or an account.
fn shows_last_digits(text: &str) -> bool {
    let is_mask = |letter: char| {
        matches!(letter, '•' | '·' | '∙' | '●' | '*' | '＊' | '✱' | '⁎' | '‧' | '⋅' | '․' | '…')
    };
    let letters: Vec<char> = text.chars().collect();
    letters.iter().enumerate().any(|(at, letter)| {
        if !letter.is_ascii_digit() || at == 0 || letters[at - 1].is_ascii_digit() {
            return false;
        }
        let digits = letters[at..].iter().take_while(|letter| letter.is_ascii_digit()).count();
        let before: Vec<char> = letters[..at]
            .iter()
            .rev()
            .copied()
            .skip_while(|letter| matches!(letter, ' ' | '-' | '\u{a0}'))
            .take(2)
            .collect();
        // A telephone is masked too, but it has more digits at its beginning, and a time has a point before it.
        let masked = match before.as_slice() {
            ['…', ..] => true,
            [one, two] => is_mask(*one) && is_mask(*two),
            _ => false,
        };
        (3..=4).contains(&digits) && masked && !text.trim_start().starts_with('+')
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_digits_of_a_card_are_recognised_however_they_are_masked() {
        for text in [
            "Visa •••• 1111",
            "Visa ••1111",
            "Mastercard **** 4242",
            "DE89 •••• 3000",
            "Konto …321",
            "····  9876",
        ] {
            assert!(shows_last_digits(text), "{text}");
        }
        for text in ["Room 1111", "2026", "+44 •••• ••34", "Level • 1234", "3.1415", "a…b 12"]
        {
            assert!(!shows_last_digits(text), "{text}");
        }
    }

    #[test]
    fn a_price_needs_no_currency() {
        for text in ["24.00", "1.250,00", "Total: 24.00", "(18,40)"] {
            assert!(is_bare_price(text), "{text}");
        }
        for text in ["18:30", "4.6", "3.1415", "Version 1.2.3", "2026", "12.03.2026", "Level 12"] {
            assert!(!is_bare_price(text), "{text}");
        }
    }

    #[test]
    fn words_that_commit_are_recognised_in_many_languages() {
        for text in [
            "Confirm UberX",
            "UberX bestätigen",
            "Taxi bestellen",
            "Confirmar UberX",
            "Réserver",
            "Prenota ora",
            "Boek nu",
            "Potwierdź przejazd",
            "Заказать такси",
            "Викликати таксі",
            "UberX'i onayla",
            "確認",
            "予約する",
            "주문하기",
            "จองเลย",
            "Đặt xe",
            "Pesan sekarang",
            "احجز الآن",
            "הזמן עכשיו",
            "बुक करें",
            "Rezervovat",
            "Megrendelem",
            "Commit to buy",
            "Start parking",
            "Swap",
            "Give monthly",
            "Reorder",
        ] {
            assert!(commits(&Plain::of(text)), "{text}");
        }
        for text in ["Back", "Zurück", "Search", "Details", "Teapot, blue", "Living room", "検索"] {
            assert!(!commits(&Plain::of(text)), "{text}");
        }
    }
}
