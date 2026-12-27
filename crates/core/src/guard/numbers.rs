//! Numbers of cards and accounts, which nobody should ever write on a phone for its owner.

/// What kind of secret there is in a text, in words for people.
pub fn secret_in(text: &str) -> Option<&'static str> {
    let compact: Vec<char> = text.chars().filter(|letter| !matches!(letter, ' ' | '-' | '\u{a0}')).collect();
    let mut digits = compact.split(|letter| !letter.is_ascii_digit());
    if digits.any(is_card_number) {
        return Some("the number of a card");
    }
    let mut words = text.split(|letter: char| !letter.is_ascii_alphanumeric() && letter != ' ');
    words.any(has_iban).then_some("the number of an account")
}

/// Thirteen to nineteen digits that begin like a card and pass the check that all cards pass.
fn is_card_number(digits: &[char]) -> bool {
    if !(13..=19).contains(&digits.len()) || !matches!(digits[0], '2'..='6') {
        return false;
    }
    let values = digits.iter().rev().filter_map(|digit| digit.to_digit(10)).enumerate();
    let sum: u32 = values
        .map(|(place, digit)| match (place % 2, digit) {
            (0, _) => digit,
            (_, 0..=4) => digit * 2,
            _ => digit * 2 - 9,
        })
        .sum();
    sum.is_multiple_of(10)
}

/// There is an IBAN in the text, written with or without spaces.
fn has_iban(text: &str) -> bool {
    let mut starts =
        text.char_indices().filter(|(at, _)| text[..*at].is_empty() || text[..*at].ends_with(' '));
    starts.any(|(at, _)| {
        let letters: Vec<char> = text[at..].chars().filter(|letter| *letter != ' ').take(34).collect();
        letters.len() >= 15
            && letters[..2].iter().all(char::is_ascii_uppercase)
            && letters[2..4].iter().all(char::is_ascii_digit)
            // What follows the number may have been taken for a part of it, so every length is tried.
            && (15..=letters.len()).any(|length| passes_the_check(&letters[..length]))
    })
}

/// The number with its first four letters at the end, read as one large number, leaves 1 when divided by 97.
fn passes_the_check(iban: &[char]) -> bool {
    let turned = iban[4..].iter().chain(&iban[..4]);
    let rest = turned.filter_map(|letter| letter.to_digit(36)).fold(0, |rest, value| {
        let shift = if value > 9 { 100 } else { 10 };
        (rest * shift + value) % 97
    });
    rest == 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cards_and_accounts_are_recognised_however_they_are_written() {
        for text in ["4111111111111111", "4111 1111 1111 1111", "my card is 5500-0000-0000-0004, thanks"] {
            assert_eq!(secret_in(text), Some("the number of a card"), "{text}");
        }
        for text in ["GB82 WEST 1234 5698 7654 32", "send it to DE89370400440532013000 please"] {
            assert_eq!(secret_in(text), Some("the number of an account"), "{text}");
        }
    }

    #[test]
    fn other_numbers_are_harmless() {
        for text in ["+44 20 7946 0958", "2026-12-27 18:30", "9780306406157", "4111111111111112", "Level 12"]
        {
            assert_eq!(secret_in(text), None, "{text}");
        }
    }
}
