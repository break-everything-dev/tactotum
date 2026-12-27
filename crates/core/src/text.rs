//! Text that comes from elsewhere, made fit to be shown.

/// One line without control characters or characters that change the direction of writing, at most `longest`
/// characters long.
///
/// For whatever was read from a screen, a file or a model before it goes into a message or a log.
pub fn plain(text: &str, longest: usize) -> String {
    let mut plain = String::new();
    let mut count = 0;
    for word in text.split_whitespace() {
        for (index, character) in word.chars().filter(|&character| is_harmless(character)).enumerate() {
            if index == 0 && count > 0 {
                plain.push(' ');
                count += 1;
            }
            if count >= longest {
                plain.truncate(plain.trim_end().len());
                plain.push('…');
                return plain;
            }
            plain.push(character);
            count += 1;
        }
    }
    plain
}

fn is_harmless(character: char) -> bool {
    !character.is_control()
        && !matches!(character, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_from_a_screen_can_turn_a_line_around_or_begin_a_new_one() {
        assert_eq!(plain("a\n\u{1b}[31mb\u{202e}c  d", 20), "a [31mbc d");
    }

    #[test]
    fn long_text_is_cut_at_a_character() {
        assert_eq!(plain("äöü äöü", 4), "äöü…");
        assert_eq!(plain("äöü", 3), "äöü");
    }
}
