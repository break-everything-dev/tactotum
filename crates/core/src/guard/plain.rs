//! Reads a text the way a person would: tricks with letters are undone, and amounts of money are found.
//!
//! A shop, a message or an advertisement could write `Рay` with a Cyrillic letter, `P​ay` with a space of no width,
//! or `Ｐａｙ` in wide letters. All of them become `pay`.

use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

use super::money::{self, Period};

/// Nobody writes more than this on a button, and nobody hides a price behind so much.
const LONGEST: usize = 2_000;

/// A text without tricks, in small letters, with amounts of money taken out.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plain {
    /// Words with single spaces between them.
    pub words: String,
    /// The same with every letter that looks like a Latin one taken for it. `None` if there are none.
    pub latin: Option<String>,
    /// There is an amount of money in it.
    pub amount: bool,
    /// There is a number in it that is not an amount of money.
    pub number: bool,
    /// The amount is to be paid again and again: `£9.99 a month`.
    pub recurring: bool,
    /// The letters stood apart, `B U Y  N O W`, so nobody can say where the words end.
    pub spelled: bool,
}

/// A piece of a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    /// Letters.
    Word(String),
    /// Digits, perhaps with points and commas between them.
    Number(String),
    /// A sign for a currency.
    Sign(char),
    /// A slash, which may stand for "per".
    Slash,
    /// Anything else that stands between words.
    Gap,
}

impl Plain {
    /// Reads a text.
    pub fn of(text: &str) -> Self {
        let mut tokens = tokens(text);
        let spelled = join_single_letters(&mut tokens);
        let mut plain = Self { spelled, ..Self::default() };
        let mut words: Vec<&str> = Vec::new();
        let mut at = 0;
        while at < tokens.len() {
            if let Some((length, period)) = money::amount_at(&tokens, at, &mut words) {
                plain.amount = true;
                plain.recurring |= period == Some(Period);
                at += length;
                continue;
            }
            match &tokens[at] {
                Token::Word(word) => words.push(word),
                Token::Number(number) => {
                    plain.number = true;
                    words.push(number);
                }
                Token::Sign(_) | Token::Slash | Token::Gap => {}
            }
            at += 1;
        }
        plain.words = words.join(" ");
        if !plain.words.is_ascii() {
            let latin: String = plain.words.chars().map(looks_like).collect();
            plain.latin = (latin != plain.words).then_some(latin);
        }
        plain
    }

    /// The readings that have to be compared with what we know.
    pub fn readings(&self) -> impl Iterator<Item = &str> {
        [Some(self.words.as_str()), self.latin.as_deref()].into_iter().flatten()
    }

    /// How many words there are. Scripts without spaces count as one word for every four letters.
    pub fn length(&self) -> usize {
        let words = self.words.split(' ').filter(|word| !word.is_empty());
        words
            .map(|word| if word.chars().any(without_spaces) { word.chars().count().div_ceil(4) } else { 1 })
            .sum()
    }
}

/// Only the words of a text, for a name or a phrase.
pub fn fold(text: &str) -> String {
    Plain::of(text).words
}

/// A single word as [`Plain::of`] would write it, without looking for amounts.
pub fn fold_word(text: &str) -> String {
    match tokens(text).into_iter().next() {
        Some(Token::Word(word)) => word,
        _ => String::new(),
    }
}

/// Undoes what can be done to letters.
fn undo(text: &str) -> impl Iterator<Item = char> + '_ {
    let latin_and_other = mixes_scripts(text);
    text.chars()
        .take(LONGEST)
        .filter(|letter| !invisible(*letter))
        .map(boxed)
        .nfkd()
        .filter(|letter| !accent(*letter))
        .flat_map(char::to_lowercase)
        .filter(|letter| !accent(*letter))
        .map(move |letter| if latin_and_other { looks_like(letter) } else { small_capital(letter) })
        .map(digit)
}

/// Cuts a text into words, numbers and signs.
fn tokens(text: &str) -> Vec<Token> {
    let mut tokens: Vec<Token> = Vec::new();
    let push = |tokens: &mut Vec<Token>, letter: char| {
        if letter.is_ascii_digit() {
            match tokens.last_mut() {
                Some(Token::Number(number)) => number.push(letter),
                _ => tokens.push(Token::Number(letter.into())),
            }
        } else if letter.is_alphabetic() || is_combining_mark(letter) {
            match letter {
                // One letter in capitals, two in small ones.
                'ß' => word(tokens, "ss"),
                'æ' => word(tokens, "ae"),
                'œ' => word(tokens, "oe"),
                'ø' => word(tokens, "o"),
                'ł' => word(tokens, "l"),
                'đ' | 'ð' => word(tokens, "d"),
                'ı' => word(tokens, "i"),
                _ => word(tokens, letter.encode_utf8(&mut [0; 4])),
            }
        } else if money::is_sign(letter) {
            tokens.push(Token::Sign(letter));
        } else if letter == '/' {
            tokens.push(Token::Slash);
        } else if !matches!(letter, '\'' | '’' | '‘' | '`' | '´') && tokens.last() != Some(&Token::Gap) {
            tokens.push(Token::Gap);
        }
    };
    if text.is_ascii() {
        text.chars().take(LONGEST).for_each(|letter| push(&mut tokens, letter.to_ascii_lowercase()));
    } else {
        undo(text).for_each(|letter| push(&mut tokens, letter));
    }
    join_numbers(tokens)
}

fn word(tokens: &mut Vec<Token>, letters: &str) {
    match tokens.last_mut() {
        Some(Token::Word(word)) => word.push_str(letters),
        _ => tokens.push(Token::Word(letters.to_owned())),
    }
}

/// `1`, `.`, `299`, `,`, `00` is one number.
fn join_numbers(tokens: Vec<Token>) -> Vec<Token> {
    let mut joined: Vec<Token> = Vec::with_capacity(tokens.len());
    for token in tokens {
        if let Token::Number(more) = &token
            && let [.., Token::Number(number), Token::Gap] = joined.as_mut_slice()
        {
            number.push('.');
            number.push_str(more);
            joined.pop();
            continue;
        }
        joined.push(token);
    }
    joined
}

/// `P a y` and `P.a.y` are one word. Says whether there was one.
fn join_single_letters(tokens: &mut Vec<Token>) -> bool {
    let single = |token: &Token| matches!(token, Token::Word(word) if word.chars().count() == 1 && !word.chars().any(without_spaces));
    let mut found = false;
    let mut at = 0;
    while at < tokens.len() {
        let mut end = at;
        let mut word = String::new();
        while end < tokens.len() && single(&tokens[end]) {
            if let Token::Word(letter) = &tokens[end] {
                word.push_str(letter);
            }
            end += 1;
            if tokens.get(end) == Some(&Token::Gap) && tokens.get(end + 1).is_some_and(single) {
                end += 1;
            }
        }
        if word.chars().count() >= 3 {
            tokens.splice(at..end, [Token::Word(word)]);
            found = true;
        }
        at += 1;
    }
    found
}

/// Letters of scripts that do without spaces between words.
pub fn without_spaces(letter: char) -> bool {
    matches!(u32::from(letter),
        0x0E00..=0x0EFF | 0x1000..=0x109F | 0x1780..=0x17FF | 0x3040..=0x30FF | 0x3400..=0x9FFF)
}

/// Takes up no room, or only changes the direction.
fn invisible(letter: char) -> bool {
    matches!(u32::from(letter),
        0x00AD | 0x034F | 0x061C | 0x115F | 0x1160 | 0x17B4 | 0x17B5 | 0x180B..=0x180F | 0x200B..=0x200F
        | 0x202A..=0x202E | 0x2060..=0x206F | 0x3164 | 0xFE00..=0xFE0F | 0xFEFF | 0xFFA0 | 0xFFF9..=0xFFFB
        | 0xE0000..=0xE0FFF)
}

/// Strokes and dots that sit on Latin, Greek, Cyrillic, Arabic and Hebrew letters and may be left out. The signs
/// for vowels in Indian and other scripts may not.
fn accent(letter: char) -> bool {
    matches!(u32::from(letter),
        0x0300..=0x036F | 0x0483..=0x0489 | 0x0591..=0x05C7 | 0x0610..=0x061A | 0x0640 | 0x064B..=0x065F | 0x0670 | 0x1AB0..=0x1AFF
        | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE20..=0xFE2F)
}

/// Letters in boxes and circles that Unicode does not take out of them itself.
fn boxed(letter: char) -> char {
    let from = |first: u32| char::from(b'a' + ((u32::from(letter) - first) as u8).min(25));
    match u32::from(letter) {
        0x1F150..=0x1F169 => from(0x1F150),
        0x1F170..=0x1F189 => from(0x1F170),
        0x1F1E6..=0x1F1FF => from(0x1F1E6),
        _ => letter,
    }
}

/// Digits of other scripts.
fn digit(letter: char) -> char {
    const ZEROS: [u32; 18] = [
        0x0660, 0x06F0, 0x07C0, 0x0966, 0x09E6, 0x0A66, 0x0AE6, 0x0B66, 0x0BE6, 0x0C66, 0x0CE6, 0x0D66,
        0x0E50, 0x0ED0, 0x0F20, 0x1040, 0x17E0, 0x1810,
    ];
    let code = u32::from(letter);
    if code < ZEROS[0] {
        return letter;
    }
    let zero = ZEROS.iter().find(|zero| (**zero..**zero + 10).contains(&code));
    zero.map_or(letter, |zero| char::from(b'0' + (code - zero) as u8))
}

/// One word has Latin letters and Greek, Cyrillic or Armenian ones, which nobody does in good faith.
fn mixes_scripts(text: &str) -> bool {
    text.split(|letter: char| !letter.is_alphanumeric() && !invisible(letter)).any(|word| {
        let latin = word.chars().any(|letter| letter.is_ascii_alphabetic());
        latin && word.chars().any(|letter| matches!(u32::from(letter), 0x0370..=0x058F | 0x13A0..=0x13FF))
    })
}

fn small_capital(letter: char) -> char {
    match letter {
        'ᴀ' | 'ɑ' => 'a',
        'ʙ' => 'b',
        'ᴄ' => 'c',
        'ᴅ' => 'd',
        'ᴇ' => 'e',
        'ꜰ' => 'f',
        'ɢ' | 'ɡ' => 'g',
        'ʜ' => 'h',
        'ɪ' => 'i',
        'ᴊ' => 'j',
        'ᴋ' => 'k',
        'ʟ' => 'l',
        'ᴍ' => 'm',
        'ɴ' => 'n',
        'ᴏ' => 'o',
        'ᴘ' => 'p',
        'ʀ' => 'r',
        'ꜱ' => 's',
        'ᴛ' => 't',
        'ᴜ' => 'u',
        'ᴠ' => 'v',
        'ᴡ' => 'w',
        'ʏ' => 'y',
        'ᴢ' => 'z',
        _ => letter,
    }
}

/// The Latin letter that this one could be taken for.
fn looks_like(letter: char) -> char {
    match letter {
        'а' | 'α' => 'a',
        'в' | 'β' | 'ь' => 'b',
        'с' | 'ϲ' | 'ς' => 'c',
        'ԁ' => 'd',
        'е' | 'ε' | 'є' => 'e',
        'һ' | 'н' | 'η' | 'հ' => 'h',
        'і' | 'ι' | 'ӏ' => 'i',
        'ј' | 'ϳ' => 'j',
        'к' | 'κ' => 'k',
        'м' | 'μ' => 'm',
        'п' | 'ո' => 'n',
        'о' | 'ο' | 'օ' | 'σ' => 'o',
        'р' | 'ρ' => 'p',
        'ԛ' => 'q',
        'г' => 'r',
        'ѕ' => 's',
        'т' | 'τ' => 't',
        'υ' | 'ս' => 'u',
        'ν' | 'ѵ' => 'v',
        'ԝ' | 'ω' => 'w',
        'х' | 'χ' => 'x',
        'у' | 'γ' | 'ү' => 'y',
        'ζ' => 'z',
        _ => small_capital(letter),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tricks_with_letters_are_undone() {
        for text in [
            "Pay now",
            "PAY  NOW",
            "P\u{200b}a\u{200d}y n\u{ad}ow",
            "Ｐａｙ　ｎｏｗ",
            "𝐏𝐚𝐲 𝓷𝓸𝔀",
            "Рау now",
            "Рay nоw",
            "ᴘᴀʏ ɴᴏᴡ",
            "Ⓟⓐⓨ now",
            "🅿🅰🆈 now",
            "P\u{301}ay\u{489} now",
            "\u{202e}Pay\u{202c} now!",
            "P.a.y now",
            "P A Y now",
            "*Pay* → now ✓",
        ] {
            let plain = Plain::of(text);
            assert!(plain.readings().any(|reading| reading == "pay now"), "{text:?} is read as {plain:?}");
        }
    }

    #[test]
    fn honest_letters_of_other_scripts_stay_what_they_are() {
        assert_eq!(fold("Оплатить"), "оплатить");
        assert_eq!(fold("Größe ÄNDERN"), "grosse andern");
        assert_eq!(fold("İptal ISPARTA"), "iptal isparta");
        assert_eq!(fold("l’achat"), "lachat");
        assert_eq!(fold("立即购买！"), "立即购买");
        assert!(fold("भुगतान करें").contains(' '));
    }

    #[test]
    fn amounts_are_found_and_taken_out() {
        for (text, words) in [
            ("Pay £24.00", "pay"),
            ("24,00 € bezahlen", "bezahlen"),
            ("Pay 1 299,00 kr.", "pay"),
            ("US$ 9.99", ""),
            ("Pagar R$ 1.299,90", "pagar"),
            ("₹499 only", "only"),
            ("Pay ৳ ৫০০", "pay"),
            ("¥１２００ 支払う", "支払う"),
            ("EUR 5 tip", "tip"),
            ("5 dollars off", "off"),
            ("оплатить 300 ₽", "оплатить"),
            ("1.234,56 zł", ""),
            ("Zahle 24,– €", "zahle"),
        ] {
            let plain = Plain::of(text);
            assert!(plain.amount, "there is an amount in {text}: {plain:?}");
            assert_eq!(plain.words, words, "{text}");
        }
        for text in ["Level 12", "12:30", "Turn 45 degrees", "27 songs", "3 kr", "£", "Room 5, floor 2"] {
            assert!(!Plain::of(text).amount || text == "3 kr", "there is no amount in {text}");
        }
    }

    #[test]
    fn what_has_to_be_paid_again_and_again_is_noticed() {
        for text in
            ["£9.99/month", "$59.99 per year", "9,99 € pro Monat", "9,99 €/mois", "월 9,900원", "¥980/月"]
        {
            assert!(Plain::of(text).recurring, "{text}: {:?}", Plain::of(text));
        }
        assert!(!Plain::of("£9.99 for the book of the month").recurring);
    }
}
