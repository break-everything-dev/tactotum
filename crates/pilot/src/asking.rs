//! Whether the owner wants to know something, or only to have something done. An answer is only good for one day, while
//! "The lamp is on" can be said again tomorrow without asking anybody.

use tactotum_core::words::{changes_daily, comparable};

/// Whoever says this wants to know something, wherever it stands.
const WANTS_TO_KNOW: &[&str] = &[
    "what",
    "how",
    "which",
    "who",
    "whose",
    "when",
    "whether",
    "tell me",
    "tell us",
    "let me know",
    "show me",
    "give me",
    "find out",
    "look up",
    "look it up",
    "look them up",
    "write down",
];

/// These do as well, unless they are names of things: "check whether", but not "the daily check".
const ORDERS: &[&str] = &["check", "read", "remember", "report", "say"];

/// These only do at the beginning of a sentence or a part of it: "list the songs", but not "my shopping list".
const ORDERS_AT_THE_BEGINNING: &[&str] = &["list", "note"];

/// What stands before the name of a thing.
const BEFORE_THINGS: &[&str] =
    &["a", "an", "as", "daily", "every", "his", "her", "my", "our", "that", "the", "their", "this", "your"];

/// After these an order may begin.
const BEFORE_ORDERS: &[&str] = &["also", "and", "finally", "just", "now", "please", "then", "to", "you"];

/// One word of the instructions.
struct Word<'a> {
    says: &'a str,
    /// It stands at the beginning, or behind a comma or a full stop.
    begins: bool,
}

/// The owner wants to know something, rather than only have something done. In doubt they do: to ask a model once more is
/// better than to tell them what was true yesterday.
pub fn asks_something(instructions: &str) -> bool {
    if instructions.contains('?') {
        return true;
    }
    // A "check-in" is a thing that many games have every day.
    let wanted = comparable(instructions).replace("check-in", "checkin").replace("check-out", "checkout");
    let words = split(&wanted);
    let phrase = |at: usize, phrase: &str| {
        phrase
            .split(' ')
            .enumerate()
            .all(|(nth, part)| words.get(at + nth).is_some_and(|word| word.says == part))
    };
    words.iter().enumerate().any(|(at, word)| {
        let before = at.checked_sub(1).and_then(|before| words.get(before)).map_or("", |word| word.says);
        let begins = word.begins || BEFORE_ORDERS.contains(&before);
        let is_thing = !word.begins && BEFORE_THINGS.contains(&before);
        WANTS_TO_KNOW.iter().any(|known| phrase(at, known))
            || word.says.starts_with("summar")
            || ORDERS.contains(&word.says) && !is_thing
            || ORDERS_AT_THE_BEGINNING.contains(&word.says) && begins
    })
}

/// What stands in quotation marks: “See you at six”.
pub fn quoted_texts(instructions: &str) -> Vec<&str> {
    const MARKS: &[(char, &[char])] = &[
        ('“', &['”', '“']),
        ('„', &['“', '”']),
        ('"', &['"']),
        ('«', &['»']),
        ('»', &['«']),
        ('‘', &['’']),
        ('「', &['」']),
        ('『', &['』']),
    ];
    let mut texts = Vec::new();
    let mut rest = instructions;
    while let Some((begin, open)) =
        rest.char_indices().find(|(_, mark)| MARKS.iter().any(|(open, _)| open == mark))
    {
        rest = &rest[begin + open.len_utf8()..];
        let closing = MARKS.iter().find(|(mark, _)| *mark == open).map_or(&[][..], |(_, closing)| closing);
        let Some(end) = rest.find(closing) else { break };
        texts.push(rest[..end].trim());
        rest = &rest[end + rest[end..].chars().next().map_or(0, char::len_utf8)..];
    }
    texts.retain(|text| !text.is_empty());
    texts
}

/// The task ends with a draft, which stays where it is: "Write to Robin, but do not send it".
pub fn wants_it_unsent(instructions: &str) -> bool {
    const SAYS_SO: &[&str] = &[
        "draft",
        "a draft",
        "do not send",
        "dont send",
        "don t send",
        "not send",
        "not be sent",
        "without sending",
        "not sending",
        "never send",
        "do not post",
        "don t post",
        "dont post",
        "without posting",
        "not post",
        "do not submit",
        "don t submit",
        "without submitting",
        "not submit",
    ];
    let wanted = comparable(instructions);
    let words = split(&wanted);
    let text = words.iter().map(|word| word.says).collect::<Vec<_>>().join(" ");
    SAYS_SO.iter().any(|known| format!(" {text} ").contains(&format!(" {known} ")))
}

fn split(text: &str) -> Vec<Word<'_>> {
    let mut words = Vec::new();
    let mut begins = true;
    for part in text.split_inclusive(|letter: char| !letter.is_alphanumeric()) {
        let says = part.trim_end_matches(|letter: char| !letter.is_alphanumeric());
        if !says.is_empty() {
            words.push(Word { says, begins });
            begins = false;
        }
        begins |= part.ends_with(['.', ',', ';', ':', '!', '(', '\n', '–', '—']);
    }
    words
}

/// What was said at the end, if it will be true tomorrow as well. Not if somebody wanted to know something, and not if
/// there is a number or a day in it that the task does not speak of.
pub fn lasting(say: &str, instructions: &str) -> Option<String> {
    let wanted = comparable(instructions);
    let bare = |word: &str| -> String { word.chars().filter(|letter| letter.is_alphanumeric()).collect() };
    let wanted: Vec<String> = wanted.split(' ').map(bare).collect();
    let said = comparable(say);
    let mut before_is_wanted = false;
    let news: Vec<&str> = said
        .split(' ')
        .filter(|word| {
            let word = bare(word);
            // "7:00" may well be "7:00 AM" on the phone.
            let is_wanted = wanted.contains(&word) || before_is_wanted && matches!(&*word, "am" | "pm");
            before_is_wanted = is_wanted;
            !is_wanted
        })
        .collect();
    (!asks_something(instructions) && !changes_daily(&news.join(" "))).then(|| say.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_wants_to_know_something_is_understood() {
        for instructions in [
            "Open the settings and tell me how full the battery is, in percent.",
            "What does the unknown number want from me",
            "Is it going to rain?",
            "Open the shop, check the price of the lamp.",
            "Check that the front door is locked",
            "Open the news and read the first headline",
            "Please list the new songs",
            "Open Notes. List what is there",
            "Summarise my unread mails",
            "Look it up in Chatter: the price of the lamp",
            "Go to the weather app and note the temperature",
            "Show me the timetable",
        ] {
            assert!(asks_something(instructions), "{instructions}");
        }
    }

    #[test]
    fn what_stands_in_quotation_marks_is_found() {
        assert_eq!(
            quoted_texts("Send “See you at six” to Robin's \"old\" number"),
            ["See you at six", "old"]
        );
        assert_eq!(quoted_texts("Schreibe „Bis um sechs“ an «Robin»"), ["Bis um sechs", "Robin"]);
        assert_eq!(quoted_texts("Say “hello to Robin"), [""; 0]);
    }

    #[test]
    fn whoever_only_wants_something_done_is_not_misunderstood() {
        for instructions in [
            "If it is on already, leave it on.",
            "Play the playlist Evening calm.",
            "Open Green Notes and tap the button list.",
            "Add milk to my shopping list",
            "Do the daily check-in in Gem Garden",
            "Turn off all lights in the whole house and show the clock",
            "Mark all messages as read",
            "Turn on the reading lamp",
            "Create a new note with the text Hello",
        ] {
            assert!(!asks_something(instructions), "{instructions}");
        }
    }

    #[test]
    fn what_was_asked_for_is_true_tomorrow_as_well() {
        let timeout = "Set the screen timeout to 5 minutes, it is under Display already.";
        assert!(lasting("The screen timeout is 5 minutes now.", timeout).is_some());
        assert!(lasting("The timeout was changed from 30 seconds to 5 minutes.", timeout).is_none());
        assert!(lasting("The alarm is set for 7:00 AM.", "Set an alarm for 7:00").is_some());
        assert!(lasting("Level 13 is done.", "Play a level in Gem Garden").is_none());
        assert!(lasting("The battery is at half.", "Tell me how full the battery is").is_none());
    }
}
