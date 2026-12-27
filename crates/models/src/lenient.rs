//! Reads JSON as models write it: in a fence of Markdown, after some thinking aloud, with a comma too many, with the
//! wrong quotation marks, or without its end.

use serde_json::{Map, Number, Value};

/// Nobody means it when it goes deeper.
const DEEPEST: usize = 40;

/// The first object in a text. `None` if there is nothing like one.
pub fn read(text: &str) -> Option<Value> {
    let text = after_thinking(text);
    let start = text.find('{')?;
    let value = serde_json::from_str(text.trim()).ok().or_else(|| {
        let mut reader = Reader { letters: text[start..].chars().collect(), at: 0 };
        reader.value(0)
    })?;
    value.as_object().is_some_and(|fields| !fields.is_empty()).then_some(value)
}

/// What comes after `<think>…</think>`. A model that has not finished thinking has said nothing.
fn after_thinking(text: &str) -> &str {
    match (text.rfind("</think>"), text.find("<think>")) {
        (Some(end), _) => &text[end + "</think>".len()..],
        (None, Some(start)) => &text[..start],
        (None, None) => text,
    }
}

struct Reader {
    letters: Vec<char>,
    at: usize,
}

impl Reader {
    fn peek(&self) -> Option<char> {
        self.letters.get(self.at).copied()
    }

    fn next(&mut self) -> Option<char> {
        let letter = self.peek()?;
        self.at += 1;
        Some(letter)
    }

    fn skip(&mut self, what: impl Fn(char) -> bool) {
        while self.peek().is_some_and(&what) {
            self.at += 1;
        }
    }

    /// A value, or nothing if there is none here. Whatever is open at the end of the text is closed.
    fn value(&mut self, depth: usize) -> Option<Value> {
        if depth > DEEPEST {
            return None;
        }
        self.skip(char::is_whitespace);
        match self.peek()? {
            '{' => Some(self.object(depth)),
            '[' => Some(self.array(depth)),
            quote if closing(quote).is_some() => self.string().map(Value::String),
            _ => self.word(),
        }
    }

    fn object(&mut self, depth: usize) -> Value {
        self.at += 1;
        let mut fields = Map::new();
        loop {
            self.skip(|letter| letter.is_whitespace() || letter == ',');
            match self.peek() {
                None => break,
                Some('}') => {
                    self.at += 1;
                    break;
                }
                Some(_) => {}
            }
            let before = self.at;
            let name = match self.peek().and_then(closing) {
                Some(_) => self.string(),
                None => Some(self.bare(|letter| letter == ':' || letter == '}' || letter == ',')),
            };
            self.skip(|letter| letter.is_whitespace() || letter == ':' || letter == '=');
            // A name without a value is what is left of a text that was cut off.
            if let (Some(name), Some(value)) = (name, self.value(depth + 1)) {
                fields.insert(name, value);
            }
            if self.at == before {
                self.at += 1;
            }
        }
        Value::Object(fields)
    }

    fn array(&mut self, depth: usize) -> Value {
        self.at += 1;
        let mut values = Vec::new();
        loop {
            self.skip(|letter| letter.is_whitespace() || letter == ',');
            match self.peek() {
                None | Some('}') => break,
                Some(']') => {
                    self.at += 1;
                    break;
                }
                Some(_) => {}
            }
            let before = self.at;
            values.extend(self.value(depth + 1));
            if self.at == before {
                self.at += 1;
            }
        }
        Value::Array(values)
    }

    fn string(&mut self) -> Option<String> {
        let end = closing(self.next()?)?;
        let mut text = String::new();
        while let Some(letter) = self.next() {
            match letter {
                '\\' => match self.next() {
                    Some('n') => text.push('\n'),
                    Some('t') => text.push('\t'),
                    Some('r') => text.push('\r'),
                    Some('b' | 'f') | None => {}
                    Some('u') => text.push(self.escaped().unwrap_or('\u{fffd}')),
                    Some(other) => text.push(other),
                },
                letter if letter == end && self.ends_here(end) => break,
                letter => text.push(letter),
            }
        }
        Some(text)
    }

    /// `'don't'` does not end at the apostrophe: what follows the end of a string is a comma, a colon or a bracket.
    fn ends_here(&self, end: char) -> bool {
        if end == '"' {
            return true;
        }
        let next = self.letters[self.at..].iter().find(|letter| !letter.is_whitespace());
        next.is_none_or(|letter| matches!(letter, ',' | ':' | '}' | ']'))
    }

    /// The four digits after `\u`, and the second half of a pair if there is one.
    fn escaped(&mut self) -> Option<char> {
        let first = self.four_digits()?;
        if !(0xD800..0xDC00).contains(&first) {
            return char::from_u32(first);
        }
        if self.letters.get(self.at..self.at + 2)? != ['\\', 'u'] {
            return None;
        }
        self.at += 2;
        let second = self.four_digits()?.checked_sub(0xDC00)?;
        char::from_u32(0x10000 + ((first - 0xD800) << 10) + second)
    }

    fn four_digits(&mut self) -> Option<u32> {
        let digits: String = self.letters.get(self.at..self.at + 4)?.iter().collect();
        let value = u32::from_str_radix(&digits, 16).ok()?;
        self.at += 4;
        Some(value)
    }

    /// Letters without quotation marks, up to where they must end.
    fn bare(&mut self, end: impl Fn(char) -> bool) -> String {
        let from = self.at;
        self.skip(|letter| !end(letter) && letter != '\n');
        self.letters[from..self.at].iter().collect::<String>().trim().to_owned()
    }

    fn word(&mut self) -> Option<Value> {
        let word = self.bare(|letter| matches!(letter, ',' | '}' | ']' | ':'));
        Some(match word.as_str() {
            "" => return None,
            "true" | "True" | "yes" => Value::Bool(true),
            "false" | "False" | "no" => Value::Bool(false),
            "null" | "None" | "undefined" => Value::Null,
            number if number.parse::<i64>().is_ok() => Value::Number(number.parse::<i64>().ok()?.into()),
            number if number.parse::<f64>().is_ok_and(f64::is_finite) => {
                Value::Number(Number::from_f64(number.parse().ok()?)?)
            }
            other => Value::String(other.to_owned()),
        })
    }
}

/// What ends a string that begins like this.
const fn closing(quote: char) -> Option<char> {
    match quote {
        '"' => Some('"'),
        '\'' => Some('\''),
        '“' => Some('”'),
        '`' => Some('`'),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use serde_json::json;

    use super::*;

    #[test]
    fn what_models_write_is_understood() {
        let wanted = json!({ "why": "it is there", "do": [{ "act": "tap", "on": 5 }] });
        for text in [
            r#"{"why": "it is there", "do": [{"act": "tap", "on": 5}]}"#,
            "```json\n{\"why\": \"it is there\", \"do\": [{\"act\": \"tap\", \"on\": 5}]}\n```",
            r#"Sure! Here it is: {"why": "it is there", "do": [{"act": "tap", "on": 5}]} I hope this helps."#,
            r#"<think>Should I {tap}?</think>{"why": "it is there", "do": [{"act": "tap", "on": 5}]}"#,
            r#"{"why": "it is there", "do": [{"act": "tap", "on": 5,},],}"#,
            "{'why': 'it is there', 'do': [{'act': 'tap', 'on': 5}]}",
            r#"{why: "it is there", do: [{act: "tap", on: 5}]}"#,
            "{“why”: “it is there”, “do”: [{“act”: “tap”, “on”: 5}]}",
            r#"{"why": "it is there", "do": [{"act": "tap", "on": 5"#,
            r#"{"why": "it is there", "do": [{"act": "tap", "on": 5}], "sa"#,
        ] {
            assert_eq!(read(text), Some(wanted.clone()), "{text}");
        }
    }

    #[test]
    fn an_apostrophe_does_not_end_a_text() {
        assert_eq!(read("{'say': 'don't stop'}"), Some(json!({ "say": "don't stop" })));
    }

    #[test]
    fn a_line_break_in_a_text_is_no_trouble() {
        assert_eq!(read("{\"say\": \"one\ntwo\"}"), Some(json!({ "say": "one\ntwo" })));
        assert_eq!(read(r#"{"say": "caf\u00e9 \ud83c\udf3b"#), Some(json!({ "say": "café 🌻" })));
    }

    #[test]
    fn nothing_is_made_of_nothing() {
        for text in ["", "I cannot do that.", "{}", "<think>hm", "[1, 2]", "}{"] {
            assert_eq!(read(text), None, "{text}");
        }
    }

    proptest! {
        #[test]
        fn no_text_upsets_it(text in "\\PC{0,200}", brackets in "[\\[{\"',:a1 \\\\]{0,200}") {
            let _ = read(&text);
            let _ = read(&brackets);
        }

        #[test]
        fn real_json_is_read_as_it_is(
            text in "\\PC{0,20}", number in any::<i32>(), flag in any::<bool>(), cut in 0usize..200,
        ) {
            let value = json!({ "text": text, "list": [{ "number": number }, { "flag": flag }], "none": null });
            let written = value.to_string();
            let mut lenient = Reader { letters: written.chars().collect(), at: 0 };
            prop_assert_eq!(lenient.value(0), Some(value));
            let part: String = written.chars().take(cut).collect();
            let _ = read(&part);
        }
    }
}
