//! Cuts a sentence into words that mean something to a schedule, and puts up with small mistakes.

use jiff::civil::{Date, Weekday};

use super::Misunderstood;
use super::vocabulary::{NUMBERS, OFTEN_MISSPELT, ORDINALS, TENS, WORDS};

/// A stretch of time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Unit {
    Second,
    Minute,
    Hour,
    Day,
    Week,
    Month,
    Quarter,
    Year,
}

/// A part of the day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Part {
    Morning,
    Afternoon,
    Evening,
    Night,
}

/// What a word means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Word {
    /// A number, and whether it was written with letters.
    Number(u32, bool),
    /// `1st`, `third`.
    Ordinal(u32),
    /// `7:30`, and whether it can only be a time of a day with 24 hours.
    Clock(i8, i8, bool),
    /// `2027-03-03`.
    Date(Date),
    /// `3/4/2027`: two numbers and perhaps a year.
    Slashes(i8, i8, Option<i16>),
    /// A day of the week, and whether there are several of them.
    Weekday(Weekday, bool),
    /// A month, from 1 to 12.
    Month(i8),
    /// A unit, and whether there are several of them.
    Unit(Unit, bool),
    /// `daily`, `weekly`: every so many units.
    Rhythm(u32, Unit),
    Part(Part),
    Every,
    /// One of them: `a`, `an`, `per`.
    A,
    Other,
    Half,
    Past,
    Until,
    To,
    From,
    Starting,
    Between,
    For,
    Next,
    This,
    Of,
    In,
    On,
    At,
    The,
    And,
    Or,
    Except,
    Last,
    WorkingDay,
    WeekendDay,
    Working,
    Noon,
    Midnight,
    Oclock,
    Am,
    Pm,
    Today,
    Tomorrow,
    Tonight,
    Now,
    Once,
    Twice,
    Times,
    End,
    Comma,
    Semicolon,
    Dash,
    /// Says nothing: `please`, `exactly`.
    Nothing,
}

/// A word as it was written, and what it means.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Token {
    pub word: Word,
    pub written: String,
    /// What it was taken for, if there was a mistake in it.
    pub instead_of: Option<&'static str>,
}

/// Cuts the text into words.
pub(super) fn tokens(text: &str) -> Result<Vec<Token>, Misunderstood> {
    let mut tokens: Vec<Token> = Vec::new();
    for piece in pieces(text) {
        let token = token(&piece)?;
        match (tokens.last_mut(), token.word) {
            // Twenty-five, twenty five, twenty-first.
            (
                Some(Token { word: tens @ Word::Number(20..=60, true), written, .. }),
                Word::Number(ones @ 1..=9, true),
            ) => {
                let Word::Number(value, _) = *tens else { continue };
                *tens = Word::Number(value + ones, true);
                *written = format!("{written} {}", token.written);
            }
            (
                Some(Token { word: tens @ Word::Number(20 | 30, true), written, .. }),
                Word::Ordinal(ones @ 1..=9),
            ) if token.written.starts_with(char::is_alphabetic) => {
                let Word::Number(value, _) = *tens else { continue };
                *tens = Word::Ordinal(value + ones);
                *written = format!("{written} {}", token.written);
            }
            _ => tokens.push(token),
        }
    }
    Ok(tokens)
}

/// Splits at spaces and punctuation, but leaves `7:30`, `3/4/2027`, `2027-03-03`, `p.m.` and `o'clock` alone,
/// and takes `7pm` and `9-17` apart.
fn pieces(text: &str) -> Vec<String> {
    let text: String = text
        .chars()
        .map(|character| match character {
            '’' | '‘' | '`' => '\'',
            '–' | '—' | '−' | '‐' | '‑' => '-',
            '&' | '+' => '&',
            '(' | ')' | '"' | '“' | '”' | '!' => ' ',
            other if other.is_control() => ' ',
            other => other.to_lowercase().next().unwrap_or(other),
        })
        .collect();
    let mut pieces = Vec::new();
    for chunk in text.split_whitespace() {
        // Twenty-five is one number, and 9-17 is not, but a date is.
        if as_date(chunk.trim_end_matches([',', ';', '.'])).is_none() && chunk.contains('-') {
            for (index, part) in chunk.split('-').enumerate() {
                let tens = index > 0
                    && pieces.last().is_some_and(|last: &String| TENS.iter().any(|(tens, _)| tens == last));
                if index > 0 && !tens {
                    pieces.push("-".to_owned());
                }
                cut(part, &mut pieces);
            }
        } else {
            cut(chunk, &mut pieces);
        }
    }
    pieces
}

fn cut(chunk: &str, pieces: &mut Vec<String>) {
    let mut current = String::new();
    let mut characters = chunk.chars().peekable();
    while let Some(character) = characters.next() {
        let ends = matches!(character, ',' | ';' | '&') || (character == '.' && characters.peek().is_none());
        if ends {
            pieces.extend((!current.is_empty()).then(|| std::mem::take(&mut current)));
            if character != '.' {
                pieces.push(character.to_string());
            }
            continue;
        }
        // 7pm and 9h are two words, 1st and 7h30 are one.
        let digits =
            !current.is_empty() && current.chars().all(|c| c.is_ascii_digit() || matches!(c, ':' | '.'));
        if digits && character.is_alphabetic() {
            let rest: String = std::iter::once(character).chain(characters.clone()).collect();
            let rest = rest.trim_end_matches([',', ';', '.']);
            let belongs = matches!(rest, "st" | "nd" | "rd" | "th")
                || rest
                    .strip_prefix('h')
                    .is_some_and(|minutes| minutes.len() == 2 && minutes.parse::<u8>().is_ok());
            if !belongs {
                pieces.push(std::mem::take(&mut current));
            }
        }
        current.push(character);
    }
    pieces.extend((!current.is_empty()).then_some(current));
}

fn token(piece: &str) -> Result<Token, Misunderstood> {
    let known = |word| Ok(Token { word, written: piece.to_owned(), instead_of: None });
    if let Some(word) = punctuation(piece).or_else(|| number(piece)).or_else(|| vocabulary(piece)) {
        return known(word);
    }
    if let Some(word) = piece.strip_suffix("'s").and_then(vocabulary) {
        return known(word);
    }
    if let Some(refusal) = nothing_for_a_clock(piece) {
        return Err(refusal);
    }
    if let Some((name, word)) = nearly(piece) {
        let instead_of = match word {
            Word::Weekday(day, _) => super::say::weekday(day),
            Word::Month(month) => super::say::month(month).unwrap_or(name),
            _ => name,
        };
        return Ok(Token { word, written: piece.to_owned(), instead_of: Some(instead_of) });
    }
    let piece = crate::text::plain(piece, 40);
    Err(Misunderstood::new(
        format!("It is not clear what “{piece}” means here."),
        "Say it like “every weekday at 7:30” or “on the 1st and 15th at 9”.",
    ))
}

fn punctuation(piece: &str) -> Option<Word> {
    Some(match piece {
        "," => Word::Comma,
        ";" => Word::Semicolon,
        "-" => Word::Dash,
        "&" => Word::And,
        _ => return None,
    })
}

fn number(piece: &str) -> Option<Word> {
    if !piece.starts_with(|first: char| first.is_ascii_digit()) {
        let index = |list: &[&str]| list.iter().position(|&word| word == piece);
        return index(NUMBERS)
            .map(|value| Word::Number(value as u32, true))
            .or_else(|| {
                TENS.iter().find(|(tens, _)| *tens == piece).map(|&(_, value)| Word::Number(value, true))
            })
            .or_else(|| index(ORDINALS).map(|value| Word::Ordinal(value as u32 + 1)))
            .or_else(|| (piece == "thirtieth").then_some(Word::Ordinal(30)));
    }
    if let Some(date) = as_date(piece) {
        return Some(Word::Date(date));
    }
    if let Some(digits) = ["st", "nd", "rd", "th"].iter().find_map(|ending| piece.strip_suffix(ending)) {
        return digits.parse().ok().filter(|&value| value > 0).map(Word::Ordinal);
    }
    if piece.contains('/') {
        let mut parts = piece.split('/');
        let (first, second) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
        let year = parts.next().map(year).transpose().ok()?;
        return parts.next().is_none().then_some(Word::Slashes(first, second, year));
    }
    if let Some((hour, minute)) = piece.split_once([':', '.', 'h']) {
        // The seconds of 07:30:00 say nothing.
        let minute = minute.strip_suffix(":00").unwrap_or(minute);
        let two = |digits: &str| digits.len() == 2 && digits.chars().all(|digit| digit.is_ascii_digit());
        let (hours, minutes): (i8, i8) = (hour.parse().ok()?, two(minute).then(|| minute.parse().ok())??);
        let possible =
            (0..=23).contains(&hours) && (0..=59).contains(&minutes) || (hours == 24 && minutes == 0);
        return possible
            .then(|| Word::Clock(hours, minutes, hour.starts_with('0') || hours == 0 || hours > 12));
    }
    // 0730, which nobody writes for a number.
    if piece.len() == 4 && piece.starts_with('0') && piece.bytes().all(|digit| digit.is_ascii_digit()) {
        let (hours, minutes) = (piece[..2].parse().ok()?, piece[2..].parse().ok()?);
        return (minutes < 60).then_some(Word::Clock(hours, minutes, true));
    }
    piece.parse().ok().map(|value| Word::Number(value, false))
}

/// 27 and 2027 are the same year.
fn year(digits: &str) -> Result<i16, ()> {
    let value: i16 = digits.parse().map_err(drop)?;
    match digits.len() {
        2 => Ok(2000 + value),
        4 => Ok(value),
        _ => Err(()),
    }
}

/// `2027-03-03`, `3.3.2027`.
fn as_date(piece: &str) -> Option<Date> {
    let split = |by: char| -> Option<Vec<i16>> {
        let parts: Vec<i16> = piece.split(by).map(str::parse).collect::<Result<_, _>>().ok()?;
        (parts.len() == 3).then_some(parts)
    };
    let (year, month, day) = match (split('-'), split('.')) {
        (Some(parts), _) if parts[0] > 1000 => (parts[0], parts[1], parts[2]),
        (_, Some(parts)) if parts[2] > 1000 => (parts[2], parts[1], parts[0]),
        _ => return None,
    };
    Date::new(year, i8::try_from(month).ok()?, i8::try_from(day).ok()?).ok()
}

fn vocabulary(piece: &str) -> Option<Word> {
    WORDS.iter().find(|(name, _)| *name == piece).map(|&(_, word)| word)
}

/// The one word that differs from this one in a single letter, if there is just one.
fn nearly(piece: &str) -> Option<(&'static str, Word)> {
    if let Some(&(_, meant)) = OFTEN_MISSPELT.iter().find(|(misspelt, _)| *misspelt == piece) {
        return vocabulary(meant).map(|word| (meant, word));
    }
    if piece.chars().count() < 4 {
        return None;
    }
    let numbers = NUMBERS.iter().enumerate().map(|(value, &name)| (name, Word::Number(value as u32, true)));
    let ordinals = ORDINALS.iter().enumerate().map(|(index, &name)| (name, Word::Ordinal(index as u32 + 1)));
    let mut found = None;
    for (name, word) in WORDS.iter().copied().chain(numbers).chain(ordinals) {
        if name.len() >= 4 && is_one_letter_off(piece, name) {
            match found {
                Some((_, other)) if !means_the_same(other, word) => return None,
                Some(_) => {}
                None => found = Some((name, word)),
            }
        }
    }
    found
}

fn means_the_same(one: Word, other: Word) -> bool {
    match (one, other) {
        (Word::Weekday(one, _), Word::Weekday(other, _)) => one == other,
        (Word::Unit(one, _), Word::Unit(other, _)) => one == other,
        _ => one == other,
    }
}

/// One letter is wrong, missing or too many, or two have changed places.
fn is_one_letter_off(one: &str, other: &str) -> bool {
    let (one, other): (Vec<char>, Vec<char>) = (one.chars().collect(), other.chars().collect());
    let start = one.iter().zip(&other).take_while(|(a, b)| a == b).count();
    let end = one[start..].iter().rev().zip(other[start..].iter().rev()).take_while(|(a, b)| a == b).count();
    let (one, other) = (&one[start..one.len() - end], &other[start..other.len() - end]);
    match (one, other) {
        ([] | [_], [_]) | ([_], []) => true,
        ([a, b], [c, d]) => a == d && b == c,
        _ => false,
    }
}

/// Words that people use for a time, but that no clock can tell.
fn nothing_for_a_clock(piece: &str) -> Option<Misunderstood> {
    let (what, hint) = match piece {
        "sunrise" | "sunset" | "dawn" | "dusk" | "sundown" => (
            "Tactotum does not know when the sun rises and sets where you are.",
            "Give a time, such as “every day at 7”.",
        ),
        "holiday" | "holidays" | "christmas" | "easter" | "birthday" | "diwali" | "ramadan"
        | "thanksgiving" => {
            ("Tactotum does not know holidays.", "Write the date, such as “every year on 25 December at 9”.")
        }
        "when" | "whenever" | "if" | "unless" | "while" | "after" | "before" => (
            "A schedule can only follow the clock, not something that happens.",
            "Give a time, such as “every day at 18:30”. What depends on something can stand in the instructions.",
        ),
        "sometimes" | "occasionally" | "often" | "regularly" | "random" | "randomly" | "later" | "soon" => (
            "This leaves open when it should happen.",
            "Say how often, such as “every 3 hours between 9 and 18”.",
        ),
        "utc" | "gmt" | "bst" | "cet" | "cest" | "est" | "edt" | "pst" | "pdt" | "ist" => (
            "Times are those of this computer, and no others.",
            "Leave the time zone out and write the time as it is where you are.",
        ),
        "never" | "manually" | "manual" => {
            ("Without a schedule, a task only runs when you start it.", "Leave the schedule empty.")
        }
        "*" => ("This looks like a line for cron.", "Say it in words, such as “every weekday at 7:30”."),
        _ => return None,
    };
    Some(Misunderstood::hopeless(what, hint))
}
