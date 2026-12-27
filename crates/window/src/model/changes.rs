//! What has changed between two versions of a page, line by line.

use serde::Serialize;

/// So many lines that have stayed the same are shown around what has changed.
const AROUND: usize = 2;
/// Pages are short. Of longer ones only the beginning is compared.
const LONGEST: usize = 600;

/// A line of the comparison.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Line {
    /// `new`, `gone`, `same`, or `gap` where lines have been left out.
    pub how: &'static str,
    pub text: String,
    /// The same as it is shown, with the marks of the page turned into letters.
    pub html: String,
}

impl Line {
    fn new(how: &'static str, text: &str) -> Self {
        let html = super::markdown::line(text);
        let html = if how == "gone" { format!("<s>{html}</s>") } else { html };
        Self { how, text: text.to_owned(), html }
    }
}

/// How to get from `old` to `new`.
pub fn changes(old: &str, new: &str) -> Vec<Line> {
    let old: Vec<&str> = old.lines().take(LONGEST).collect();
    let new: Vec<&str> = new.lines().take(LONGEST).collect();
    // How many lines both have in common from here to the end.
    let mut common = vec![vec![0_u32; new.len() + 1]; old.len() + 1];
    for one in (0..old.len()).rev() {
        for other in (0..new.len()).rev() {
            common[one][other] = if old[one] == new[other] {
                common[one + 1][other + 1] + 1
            } else {
                common[one + 1][other].max(common[one][other + 1])
            };
        }
    }
    let mut lines = Vec::new();
    let (mut one, mut other) = (0, 0);
    let mut push = |how, text: &str| lines.push(Line::new(how, text));
    while one < old.len() || other < new.len() {
        if one < old.len() && other < new.len() && old[one] == new[other] {
            push("same", new[other]);
            (one, other) = (one + 1, other + 1);
        } else if one < old.len() && (other == new.len() || common[one + 1][other] >= common[one][other + 1])
        {
            push("gone", old[one]);
            one += 1;
        } else {
            push("new", new[other]);
            other += 1;
        }
    }
    shorten(lines)
}

/// Leaves out what is far from any change.
fn shorten(lines: Vec<Line>) -> Vec<Line> {
    let changed: Vec<bool> = lines.iter().map(|line| line.how != "same").collect();
    let near = |place: usize| {
        let from = place.saturating_sub(AROUND);
        changed[from..(place + AROUND + 1).min(changed.len())].contains(&true)
    };
    let mut short: Vec<Line> = Vec::new();
    for (place, line) in lines.into_iter().enumerate() {
        if near(place) {
            short.push(line);
        } else if short.last().is_none_or(|last| last.how != "gap") {
            short.push(Line::new("gap", "…"));
        }
    }
    // An empty line that has come or gone says nothing.
    short.retain(|line| line.how == "gap" || !line.text.trim().is_empty());
    if short.iter().any(|line| matches!(line.how, "new" | "gone")) { short } else { Vec::new() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(old: &str, new: &str) -> Vec<String> {
        changes(old, new)
            .into_iter()
            .map(|line| format!("{} {}", line.how, line.text).trim().to_owned())
            .collect()
    }

    #[test]
    fn a_line_that_was_changed_has_gone_and_come() {
        assert_eq!(
            said("a\nLevel 11\nc", "a\nLevel 12\nc"),
            ["same a", "gone Level 11", "new Level 12", "same c"]
        );
    }

    #[test]
    fn what_is_far_from_a_change_is_left_out() {
        let old = "1\n2\n3\n4\n5\n6";
        assert_eq!(said(old, "1\n2\n3\n4\n5\nsix"), ["gap …", "same 4", "same 5", "gone 6", "new six"]);
    }

    #[test]
    fn two_pages_that_are_the_same_have_no_changes() {
        assert_eq!(changes("a\nb", "a\nb"), []);
        assert_eq!(changes("a\n\nb", "a\nb"), [], "an empty line is no news");
        assert_eq!(said("", "a"), ["new a"]);
    }
}
