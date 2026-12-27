//! Finding the time in a sentence that says what to do and when: `Turn off the lamps every weekday at 22:30`.
//!
//! A sentence may speak of times that are not meant for the task: an alarm, what somebody is told, the daily reward. If
//! there is any doubt, nothing is found; whoever has written it can still say when in a field of its own.

use jiff::civil::DateTime;

use super::{Understood, read};

/// More words than these are a story.
const MOST_WORDS: usize = 80;
/// No time takes more words.
const LONGEST: usize = 16;

/// A sentence, taken apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wish {
    /// What to do.
    pub what: String,
    /// When, as it was written.
    pub when: String,
    /// What that means.
    pub understood: Understood,
}

/// A word and where it is.
#[derive(Debug, Clone)]
struct Piece {
    begin: usize,
    end: usize,
    /// In small letters, without what stands before and after it.
    word: String,
    /// It is part of something that somebody says.
    quoted: bool,
    /// A sentence ends with it.
    ends: bool,
}

/// How sure it is that a time is meant for the task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Again and again. Hardly anything else is said like this.
    Again,
    /// Once, or without saying on which days.
    Once,
}

/// What follows them is not about the task but in it, whether it comes again or not.
const NEVER_AFTER: &[&str] = &[
    "that",
    "saying",
    "says",
    "whether",
    "if",
    "because",
    "alarm",
    "alarms",
    "timer",
    "timers",
    "remind",
    "reminds",
    "reminder",
    "reminders",
    "calendar",
    "event",
    "events",
    "appointment",
    "appointments",
    "meeting",
    "meetings",
    "called",
    "named",
    "titled",
];

/// Nor is a single time after these.
const NOT_ONCE_AFTER: &[&str] = &[
    "write",
    "send",
    "message",
    "text",
    "tell",
    "say",
    "ask",
    "reply",
    "answer",
    "post",
    "invite",
    "book",
    "reserve",
    "reservation",
    "table",
    "ticket",
    "tickets",
    "flight",
    "flights",
    "train",
    "trains",
    "bus",
    "film",
    "show",
    "when",
    "until",
    "about",
    "find",
    "which",
    "what",
    "who",
];

/// Takes the time out of a sentence. `None` if there is none, or if it is not clear that it is meant for the task.
pub fn take_out(text: &str, now: DateTime) -> Option<Wish> {
    let pieces = pieces(text);
    if pieces.len() > MOST_WORDS {
        return None;
    }
    let mut found: Vec<(usize, usize, Understood)> = Vec::new();
    let mut at = 0;
    while at < pieces.len() {
        match longest(text, &pieces, at, now) {
            Some((end, understood)) => {
                found.push((at, end, understood));
                at = end;
            }
            None => at += 1,
        }
    }
    // Two of them could be for two things.
    let [(begin, end, understood)] = <[_; 1]>::try_from(found).ok()?;
    let what = without(text, &pieces, begin, end);
    let when = text[pieces[begin].begin..pieces[end - 1].end].trim_end_matches(is_mark).to_owned();
    (!what.is_empty()).then_some(Wish { what, when, understood })
}

const fn is_mark(letter: char) -> bool {
    matches!(letter, '.' | ',' | ';' | ':' | '!' | '?')
}

fn pieces(text: &str) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut quoted = false;
    let mut from = 0;
    for part in text.split_inclusive(char::is_whitespace) {
        let begin = from;
        from += part.len();
        let part = part.trim_end();
        if part.is_empty() {
            continue;
        }
        let opens = part.starts_with(['"', '“', '„', '«', '‘']);
        let closes = part.trim_end_matches(is_mark).ends_with(['"', '”', '“', '»', '’']) && part.len() > 1;
        quoted |= opens;
        let word = part.trim_matches(|letter: char| !letter.is_alphanumeric()).to_lowercase();
        let end = begin + part.len();
        pieces.push(Piece { begin, end, word, quoted, ends: part.ends_with(['.', '!', '?', ';']) });
        quoted &= !closes;
    }
    pieces
}

/// The longest time that begins with this word.
fn longest(text: &str, pieces: &[Piece], begin: usize, now: DateTime) -> Option<(usize, Understood)> {
    let kind = kind_of(pieces, begin)?;
    let sentence = pieces[..begin].iter().rposition(|piece| piece.ends).map_or(0, |last| last + 1);
    let stands_first = sentence == begin;
    let before = &pieces[sentence..begin];
    let has = |words: &[&str]| before.iter().any(|piece| words.contains(&piece.word.as_str()));
    if has(NEVER_AFTER) || kind == Kind::Once && has(NOT_ONCE_AFTER) {
        return None;
    }
    let most = pieces.len().min(begin + LONGEST);
    // Not beyond the end of the sentence, and not into what somebody says.
    let most = (begin..most).find(|&at| pieces[at].quoted).unwrap_or(most);
    let most = (begin..most).find(|&at| pieces[at].ends).map_or(most, |last| last + 1);
    (begin + 1..=most).rev().filter(|&end| !leads_on(&pieces[end - 1].word)).find_map(|end| {
        let when = text[pieces[begin].begin..pieces[end - 1].end].trim_matches(is_mark);
        let understood = read(when, now).ok()?;
        let has_time = !understood.notes.iter().any(|note| note.starts_with("No time was given"));
        let words = &pieces[begin..end];
        // "The daily reward", "the weekly offers", "from Mondays": such words say when only together with a time.
        let says_every = matches!(words[0].word.as_str(), "every" | "each")
            || words[0].word == "on" && words.get(1).is_some_and(|next| is_day_of_many(&next.word));
        let ends_sentence = pieces[end - 1].ends || end == pieces.len();
        let is_meant = match kind {
            Kind::Again => has_time || says_every,
            Kind::Once => has_time && (ends_sentence || stands_first) && is_exact(words),
        };
        is_meant.then_some((end, understood))
    })
}

/// Something has to follow, so this is not the end of a time.
fn leads_on(word: &str) -> bool {
    matches!(word, "in" | "on" | "at" | "from" | "the" | "a" | "and" | "or" | "of" | "for" | "to" | "until")
}

fn is_day_of_many(word: &str) -> bool {
    matches!(
        word,
        "weekdays"
            | "weekends"
            | "mondays"
            | "tuesdays"
            | "wednesdays"
            | "thursdays"
            | "fridays"
            | "saturdays"
            | "sundays"
    )
}

/// `at 7` can be about anything, `at 7:30`, `at 7pm` and `in 20 minutes` hardly.
fn is_exact(words: &[Piece]) -> bool {
    let is_clock = |word: &str| {
        let half = word.strip_suffix("am").or_else(|| word.strip_suffix("pm"));
        let digits = |text: &str| !text.is_empty() && text.bytes().all(|letter| letter.is_ascii_digit());
        half.is_some_and(|hour| hour.is_empty() || digits(&hour.replace([':', '.'], "")))
            || word.split_once([':', '.']).is_some_and(|(hour, minute)| digits(hour) && digits(minute))
            || matches!(word, "noon" | "midnight" | "midday" | "past" | "o'clock" | "o’clock")
    };
    let is_span = words[0].word == "in"
        && words.iter().any(|piece| matches!(piece.word.as_str(), "minute" | "minutes" | "hour" | "hours"));
    let names_a_day = matches!(words[0].word.as_str(), "tomorrow" | "today" | "tonight" | "this" | "next");
    is_span || names_a_day || words.iter().any(|piece| is_clock(&piece.word))
}

/// What a time that begins with this word would be. `None` if none does.
fn kind_of(pieces: &[Piece], begin: usize) -> Option<Kind> {
    let first = &pieces[begin];
    if first.quoted {
        return None;
    }
    let again = |word: &str| {
        matches!(word, "every" | "each" | "daily" | "weekly" | "monthly" | "yearly" | "hourly" | "nightly")
            || is_day_of_many(word)
    };
    let ahead = &pieces[begin..pieces.len().min(begin + LONGEST)];
    let sentence = ahead.iter().position(|piece| piece.ends).map_or(ahead.len(), |last| last + 1);
    match first.word.as_str() {
        word if again(word) => Some(Kind::Again),
        "at" | "on" | "in" | "from" | "between" | "tomorrow" | "today" | "tonight" | "this" | "next" => {
            let comes_again = ahead[..sentence].iter().any(|piece| again(&piece.word));
            Some(if comes_again { Kind::Again } else { Kind::Once })
        }
        _ => None,
    }
}

/// The sentence without these words, and as if they had never been there.
fn without(text: &str, pieces: &[Piece], begin: usize, end: usize) -> String {
    let before = text[..pieces[begin].begin].trim_end();
    let after = text[pieces[end - 1].end..].trim_start();
    let was_first = before.is_empty() || before.ends_with(['.', '!', '?', ';', ':']);
    let after = after.trim_start_matches(|letter: char| is_mark(letter) || letter.is_whitespace());
    let after = match after.chars().next() {
        Some(first) if was_first => first.to_uppercase().chain(after.chars().skip(1)).collect(),
        _ => after.to_owned(),
    };
    if after.is_empty() {
        return before.trim_end_matches([',', ';', ':']).trim_end().to_owned();
    }
    let gap = if before.is_empty() { "" } else { " " };
    format!("{before}{gap}{after}")
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    fn taken(text: &str) -> Option<[String; 3]> {
        let wish = take_out(text, date(2026, 12, 27).at(10, 20, 0, 0))?;
        Some([wish.what, wish.when, wish.understood.schedule.to_string()])
    }

    /// The sentence, what is left of it, the time in it, and what that means.
    const WITH_A_TIME: &str = "\
Turn off the lamps every weekday at 22:30 | Turn off the lamps | every weekday at 22:30 | Every weekday at 22:30
Turn off the lamps every weekday at 22:30. | Turn off the lamps | every weekday at 22:30 | Every weekday at 22:30
Every weekday at 22:30, turn off the lamps. | Turn off the lamps. | Every weekday at 22:30 | Every weekday at 22:30
Turn off the lamps every day at 11pm in the hall | Turn off the lamps in the hall | every day at 11pm | Every day at 23:00
At half past ten every day turn off the lamps | Turn off the lamps | At half past ten every day | Every day at 10:30
Collect the daily reward every day at 9:00 | Collect the daily reward | every day at 9:00 | Every day at 09:00
Collect the daily reward every day | Collect the daily reward | every day | Every day at 09:00
Send Robin “Hello!” on weekdays at 7:45 | Send Robin “Hello!” | on weekdays at 7:45 | Every weekday at 07:45
Open Lumen. Tomorrow at 7:30 turn it on. | Open Lumen. Turn it on. | Tomorrow at 7:30 | On 28 December 2026 at 07:30
Turn off the lamps in 20 minutes | Turn off the lamps | in 20 minutes | On 27 December 2026 at 10:40
Turn off the lamps at 22:30 | Turn off the lamps | at 22:30 | Every day at 22:30";

    #[test]
    fn a_time_is_found_wherever_it_stands() {
        for line in WITH_A_TIME.lines() {
            let parts: Vec<String> = line.split(" | ").map(str::to_owned).collect();
            assert_eq!(taken(&parts[0]).map(Vec::from), Some(parts[1..].to_vec()), "{line}");
        }
    }

    #[test]
    fn a_time_that_is_not_meant_for_the_task_is_left_alone() {
        for text in [
            "Turn off the lamps",
            "Collect the daily reward in Gem Garden",
            "Look at the weekly offers",
            "Set an alarm at 7:30",
            "Set an alarm for every weekday at 7:30",
            "Write Robin that I come at 8:15",
            "Write Robin that I swim every Monday at 9:00",
            "Write Robin “See you every Monday at 9:00”",
            "Send Robin \"I am there at 8:15\"",
            "Tell me which trains leave at 9:15",
            "Put the dentist into the calendar on Friday at 5pm",
            "Tell me tomorrow’s weather",
            "Answer every message",
            "Set the heating to 20 at 7",
            "Go to level 5 at once",
            "Turn on the lamps every day at 18:00, and turn them off every day at 23:00",
            "every weekday at 22:30",
            "",
            "“",
        ] {
            assert_eq!(taken(text), None, "{text}");
        }
    }
}
