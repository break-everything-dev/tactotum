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

/// Why a call or a message to this number may cost more than usual, in words for people. `None` if the text is no number,
/// or an ordinary one.
///
/// Numbers without the code of their country are read as they are meant in any country, so some ordinary ones are among
/// them. With the code there is no doubt.
pub fn costs_extra(text: &str) -> Option<&'static str> {
    let is_part = |letter: char| {
        letter.is_ascii_digit()
            || matches!(letter, ' ' | '\u{a0}' | '-' | '.' | '/' | '(' | ')' | '+' | '*' | '#')
    };
    if !text.contains(|letter: char| letter.is_ascii_digit()) || !text.chars().all(is_part) {
        return None;
    }
    if text.contains(['*', '#']) {
        return Some("is a code for the telephone network, which can move money or change the line");
    }
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    let abroad =
        if text.trim_start().starts_with('+') { Some(digits.as_str()) } else { digits.strip_prefix("00") };
    if let Some(number) = abroad {
        return EXTRA_ABROAD
            .iter()
            .any(|(country, starts)| {
                number.strip_prefix(country).is_some_and(|rest| {
                    let rest = rest.strip_prefix('0').unwrap_or(rest);
                    starts.is_empty() || starts.iter().any(|start| rest.starts_with(start))
                })
            })
            .then_some("costs extra");
    }
    if digits.len() <= 6 {
        return Some("is a short number, which can cost extra");
    }
    let starts = |(length, start): &(usize, &str)| {
        (*length == 0 || digits.len() == *length) && digits.starts_with(start)
    };
    EXTRA_AT_HOME
        .iter()
        .any(starts)
        .then_some("may cost extra: with the code of its country, such as +44, it is clear")
}

/// The code of a country, and how its numbers begin that cost extra. Nothing after it: all of them do.
const EXTRA_ABROAD: &[(&str, &[&str])] = &[
    ("870", &[]),
    ("881", &[]),
    ("882", &[]),
    ("883", &[]),
    ("979", &[]),
    ("1", &["900", "976"]),
    ("27", &["86"]),
    ("30", &["90"]),
    ("31", &["90"]),
    ("32", &["90", "70"]),
    ("33", &["89", "81", "82"]),
    ("34", &["803", "806", "807", "901", "902", "905", "907"]),
    ("351", &["60", "76", "64"]),
    ("353", &["15"]),
    ("358", &["600", "700"]),
    ("36", &["90"]),
    ("39", &["89", "199", "166", "144", "178"]),
    ("40", &["90"]),
    ("41", &["90", "84"]),
    ("420", &["90"]),
    ("421", &["90"]),
    ("43", &["90", "93", "81", "82"]),
    ("44", &["9", "87", "84", "70", "118"]),
    ("45", &["90"]),
    ("46", &["900", "939", "944"]),
    ("47", &["82"]),
    ("48", &["70"]),
    ("49", &["900", "137", "180", "190", "118"]),
    ("55", &["900", "300"]),
    ("61", &["19"]),
    ("64", &["900"]),
    ("7", &["803", "809"]),
    ("380", &["900"]),
    ("81", &["990", "570"]),
    ("82", &["60"]),
    ("84", &["19"]),
    ("90", &["900", "888"]),
    ("91", &["19", "186"]),
];

/// The same without the code of the country, with the length if others begin like that too. Zero stands for any length.
const EXTRA_AT_HOME: &[(usize, &str)] = &[
    // The United Kingdom, Germany, the Netherlands, Austria, Switzerland, Sweden and many others
    (0, "09"),
    (0, "0137"),
    (0, "0180"),
    (0, "0190"),
    (0, "0118"),
    (11, "087"),
    (11, "084"),
    (11, "070"),
    // France
    (10, "089"),
    (10, "081"),
    (10, "082"),
    // Spain and Portugal
    (9, "803"),
    (9, "806"),
    (9, "807"),
    (9, "905"),
    (9, "907"),
    (9, "760"),
    (9, "761"),
    (9, "762"),
    // Italy
    (0, "199"),
    (0, "892"),
    (0, "895"),
    (0, "899"),
    (0, "166"),
    // North America, Australia, Ireland, India, Vietnam
    (10, "900"),
    (10, "976"),
    (11, "1900"),
    (11, "1976"),
    (10, "190"),
    (10, "15"),
    (0, "1900"),
    // Japan, Korea, Brazil, Belgium
    (10, "0990"),
    (10, "0570"),
    (0, "060"),
    (0, "0300"),
];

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
    fn numbers_that_cost_extra_are_recognised() {
        for text in [
            "09012345678",
            "82277",
            "*123#",
            "*#06#",
            "+44 909 879 0000",
            "0900 1234567",
            "+49 900 123456",
            "1-900-555-0100",
            "+1 900 555 0100",
            "0033 899 12 34 56",
            "+881 6 1234 5678",
            "118118",
        ] {
            assert!(costs_extra(text).is_some(), "{text}");
        }
        for text in [
            "+44 20 7946 0958",
            "020 7946 0958",
            "+49 30 123456",
            "030 1234567",
            "+1 212 555 0100",
            "(212) 555-0100",
            "+63 917 123 4567",
            "+84 90 123 4567",
            "Robin",
            "Flat 12",
            "",
        ] {
            assert_eq!(costs_extra(text), None, "{text}");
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
