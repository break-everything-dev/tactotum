//! A text with a few `name: value` lines above it, taken apart so that it can be put together again as it was.

use std::fmt::{self, Display, Formatter};

const FENCE: &str = "---";

/// Such a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    /// The lines between the two fences. `None` if there are no fences.
    head: Option<Vec<Line>>,
    /// Everything below, as it was written.
    body: String,
    /// The first fence has no second one.
    pub unclosed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Line {
    /// `minutes: 20  # it is slow`
    Entry {
        name: String,
        value: String,
        /// What stands before the value, what stands for it, and what stands after it.
        before: String,
        written: String,
        after: String,
    },
    /// An empty line or a comment.
    Silent(String),
    /// Anything else.
    Nonsense(String),
}

impl Document {
    /// Takes a text apart. Anything is a document; what makes no sense in it is found by [`Document::nonsense`].
    pub fn parse(text: &str) -> Self {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let mut lines = text.split_inclusive('\n');
        let Some(first) = lines.next().filter(|line| line.trim_end() == FENCE) else {
            return Self { head: None, body: text.to_owned(), unclosed: false };
        };
        let mut head = Vec::new();
        let mut length = first.len();
        for line in lines {
            length += line.len();
            if line.trim_end() == FENCE {
                return Self { head: Some(head), body: text[length..].to_owned(), unclosed: false };
            }
            head.push(Line::parse(line.trim_end_matches(['\n', '\r'])));
        }
        Self { head: None, body: text.to_owned(), unclosed: true }
    }

    /// The names and values, in order.
    pub fn entries(&self) -> impl Iterator<Item = (&str, &str)> {
        self.head.iter().flatten().filter_map(|line| match line {
            Line::Entry { name, value, .. } => Some((name.as_str(), value.as_str())),
            _ => None,
        })
    }

    /// The first line that is neither a value nor a comment.
    pub fn nonsense(&self) -> Option<&str> {
        self.head
            .iter()
            .flatten()
            .find_map(|line| if let Line::Nonsense(line) = line { Some(line.as_str()) } else { None })
    }

    /// What stands below, without the empty lines around it.
    pub fn body(&self) -> &str {
        self.body.trim()
    }

    /// Replaces what stands below.
    pub fn set_body(&mut self, body: &str) {
        self.body = format!("{}\n", body.trim());
        self.tidy();
    }

    /// Changes a value where it stands, or adds it below the others. `None` takes its line away.
    pub fn set(&mut self, wanted: &str, new: Option<&str>) {
        let head = self.head.get_or_insert_default();
        let place = head.iter().position(|line| matches!(line, Line::Entry { name, .. } if name == wanted));
        match (place, new) {
            (Some(place), Some(new)) => {
                if let Line::Entry { value, before, written, .. } = &mut head[place] {
                    new.clone_into(value);
                    *written = quoted(new);
                    if before.ends_with(':') {
                        before.push(' ');
                    }
                }
            }
            (Some(place), None) => drop(head.remove(place)),
            (None, Some(new)) => {
                let last = head.iter().rposition(|line| matches!(line, Line::Entry { .. }));
                let line = Line::Entry {
                    name: wanted.to_owned(),
                    value: new.to_owned(),
                    before: format!("{wanted}: "),
                    written: quoted(new),
                    after: String::new(),
                };
                head.insert(last.map_or(head.len(), |last| last + 1), line);
            }
            (None, None) => {}
        }
        self.tidy();
    }

    /// There are fences only if something is between them, or if the text below would be taken for one.
    fn tidy(&mut self) {
        let empty = self.head.as_ref().is_none_or(Vec::is_empty);
        if empty {
            self.head = self.body.starts_with(FENCE).then(Vec::new);
        }
    }
}

impl Line {
    fn parse(line: &str) -> Self {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            return Self::Silent(line.to_owned());
        }
        let Some((name, rest)) = line.split_once(':') else { return Self::Nonsense(line.to_owned()) };
        if !(rest.is_empty() || rest.starts_with([' ', '\t'])) || name.trim().is_empty() {
            return Self::Nonsense(line.to_owned());
        }
        let start = line.len() - rest.trim_start().len();
        let (value, length) = unquoted(&line[start..]);
        Self::Entry {
            // "In_use", "in-use" and "in use" are the same.
            name: name.trim().to_lowercase().replace(['-', '_'], " "),
            value,
            before: line[..start].to_owned(),
            written: line[start..start + length].to_owned(),
            after: line[start + length..].to_owned(),
        }
    }
}

/// The value at the beginning, and how long it is as it stands there.
fn unquoted(rest: &str) -> (String, usize) {
    if let Some(quote @ ('"' | '\'')) = rest.chars().next() {
        let mut value = String::new();
        let mut letters = rest.char_indices().skip(1);
        while let Some((at, letter)) = letters.next() {
            let after = rest[at + letter.len_utf8()..].trim_start();
            if letter == quote && (after.is_empty() || after.starts_with('#')) {
                return (value, at + 1);
            }
            if letter == '\\' && quote == '"' {
                value.extend(letters.next().map(|(_, letter)| letter));
            } else {
                value.push(letter);
            }
        }
    }
    if rest.starts_with('#') {
        return (String::new(), 0);
    }
    let end = rest.find(" #").or_else(|| rest.find("\t#")).unwrap_or(rest.len());
    let value = rest[..end].trim_end();
    (value.to_owned(), value.len())
}

/// Puts a value into quotes if it could be misread without them, also by programs that take this for YAML.
fn quoted(value: &str) -> String {
    let risky = value.is_empty()
        || value.trim() != value
        || value.starts_with(|first: char| "\"'#[]{}&*!|>%@`,?-:".contains(first))
        || value.ends_with(':')
        || [" #", "\t#", ": "].iter().any(|sign| value.contains(sign));
    if !risky {
        return value.to_owned();
    }
    let escaped: String = value
        .chars()
        .flat_map(|letter| matches!(letter, '"' | '\\').then_some('\\').into_iter().chain([letter]))
        .collect();
    format!("\"{escaped}\"")
}

impl Display for Document {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        if let Some(head) = &self.head {
            writeln!(f, "{FENCE}")?;
            for line in head {
                match line {
                    Line::Entry { before, written, after, .. } => writeln!(f, "{before}{written}{after}")?,
                    Line::Silent(line) | Line::Nonsense(line) => writeln!(f, "{line}")?,
                }
            }
            writeln!(f, "{FENCE}")?;
        }
        f.write_str(&self.body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_read_as_people_write_them() {
        let text = "---\na: 1\nIn-Use:  skip \nb: \"x: \\\"y\\\" # z\" # note\nc: 'it is'\nd: a #b\ne:\nf: a#b\n---\n";
        let document = Document::parse(text);
        let entries: Vec<_> = document.entries().collect();
        let expected = [
            ("a", "1"),
            ("in use", "skip"),
            ("b", "x: \"y\" # z"),
            ("c", "it is"),
            ("d", "a"),
            ("e", ""),
            ("f", "a#b"),
        ];
        assert_eq!(entries, expected);
        assert_eq!(document.nonsense(), None);
        assert_eq!(document.to_string(), text);
    }

    #[test]
    fn a_text_without_fences_is_all_body() {
        let document = Document::parse("Open Lumen.\n---\nThen close it.\n");
        assert_eq!(document.entries().count(), 0);
        assert_eq!(document.body(), "Open Lumen.\n---\nThen close it.");
        assert!(!document.unclosed);
    }
}
