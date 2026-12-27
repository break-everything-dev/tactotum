//! What to do with texts from a screen before they are compared or shown.

/// Takes up no room, or only changes the direction.
const fn hidden(letter: char) -> bool {
    matches!(letter as u32, 0x00AD | 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x206F | 0xFE00..=0xFE0F | 0xFEFF)
}

/// A text from a screen, fit for a sentence: in quotes, not too long, and without anything that could upset a
/// terminal or a log.
pub fn quoted(text: &str) -> String {
    format!("“{}”", short(text, 60))
}

/// A text from a screen on one line, cut after so many letters, and without anything that is not to be seen.
pub fn short(text: &str, longest: usize) -> String {
    let clean = |letter: char| if letter.is_control() { ' ' } else { letter };
    let seen: String = text.chars().filter(|letter| !hidden(*letter)).take(4 * longest).map(clean).collect();
    let line = seen.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= longest {
        return line;
    }
    let start: String = line.chars().take(longest.saturating_sub(1)).collect();
    format!("{}…", start.trim_end())
}

/// A text for comparisons: small letters, single spaces, no punctuation at the ends.
pub fn plain(text: &str) -> String {
    let seen: String = text.chars().filter(|letter| !hidden(*letter)).flat_map(char::to_lowercase).collect();
    let words: Vec<&str> = seen.split_whitespace().collect();
    words.join(" ").trim_matches(|letter: char| letter.is_ascii_punctuation() || letter == '…').to_owned()
}

/// Days and months, which are different tomorrow. Short forms count where they are no words of their own.
#[rustfmt::skip]
const DAYS: &[&str] = &[
    "today", "yesterday", "tomorrow", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday",
    "mon", "tue", "wed", "thu", "fri", "sat", "january", "february", "march", "april", "june", "july", "august",
    "september", "october", "november", "december", "jan", "feb", "mar", "apr", "jun", "jul", "aug", "sep", "sept",
    "oct", "nov", "dec", "heute", "gestern", "morgen", "montag", "dienstag", "mittwoch", "donnerstag", "freitag",
    "samstag", "sonntag", "januar", "februar", "märz", "mai", "juni", "juli", "oktober", "dezember", "aujourdhui",
    "hier", "demain", "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche", "janvier", "février",
    "mars", "avril", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre", "hoy", "ayer",
    "mañana", "lunes", "martes", "miércoles", "jueves", "viernes", "sábado", "domingo", "enero", "febrero", "marzo",
    "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre", "oggi", "ieri",
    "domani", "lunedì", "martedì", "mercoledì", "giovedì", "venerdì", "sabato", "domenica", "gennaio", "febbraio",
    "aprile", "maggio", "giugno", "luglio", "settembre", "ottobre", "dicembre", "hoje", "ontem", "amanhã", "segunda",
    "terça", "quarta", "quinta", "sexta", "am", "pm",
];

/// The text with everything taken out that will be different on another day: numbers, times, days and months.
/// `Level 12` and `Level 13` are the same then.
pub fn timeless(text: &str) -> String {
    let words = plain(text);
    let words = words.split(' ').map(|word| {
        let letters: String = word.chars().filter(|letter| letter.is_alphanumeric()).collect();
        if letters.chars().any(char::is_numeric) || DAYS.contains(&letters.as_str()) { "#" } else { word }
    });
    let mut kept: Vec<&str> = Vec::new();
    for word in words {
        if word != "#" || kept.last() != Some(&"#") {
            kept.push(word);
        }
    }
    kept.join(" ")
}

/// Whether something in the text will be different on another day.
pub fn changes_daily(text: &str) -> bool {
    timeless(text).split(' ').any(|word| word == "#")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quoted_text_cannot_upset_a_log() {
        assert_eq!(quoted("Pay\u{202e}\n\u{1b}[31m now"), "“Pay [31m now”");
        assert_eq!(quoted(&"word ".repeat(40)).chars().count(), 62);
    }

    #[test]
    fn what_changes_daily_is_taken_out() {
        assert_eq!(timeless("Level 12"), timeless("Level 13"));
        assert_eq!(timeless("Monday, 5 January 2026"), "#");
        assert_eq!(timeless("Updated at 9:41 am"), "updated at #");
        assert_eq!(timeless("Living room"), "living room");
        assert!(changes_daily("3 new messages") && !changes_daily("Marching band"));
    }
}
