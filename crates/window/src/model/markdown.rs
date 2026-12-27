//! The pages of notebooks, made readable.
//!
//! What stands in a notebook was written by a model that has read screens. So nothing in it may load a picture, open
//! an address or bring its own markup: we know headings, lists, bold, italics and code, and show everything else as
//! it was written.

use serde::Serialize;

/// A piece of a page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Block {
    /// `heading`, `item`, `code` or `text`.
    pub kind: &'static str,
    /// Of a heading: how large it is, from 1. Of an item: how far it is indented, from 0.
    pub level: usize,
    /// `1.` of an item that is counted.
    pub mark: String,
    /// With `<b>`, `<i>` and `<tt>` and nothing else.
    pub html: String,
}

/// Takes a page apart.
pub fn blocks(page: &str) -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::new();
    let mut paragraph: Vec<&str> = Vec::new();
    let mut code: Option<Vec<&str>> = None;
    for line in page.lines() {
        if line.trim_start().starts_with("```") {
            if let Some(lines) = code.take() {
                blocks.push(verbatim(&lines));
            } else {
                finish(&mut blocks, &mut paragraph);
                code = Some(Vec::new());
            }
            continue;
        }
        if let Some(lines) = &mut code {
            lines.push(line);
            continue;
        }
        let text = line.trim();
        if let Some((level, title)) = heading(text) {
            finish(&mut blocks, &mut paragraph);
            blocks.push(block("heading", level, "", inline(title)));
        } else if let Some((mark, words)) = item(text) {
            finish(&mut blocks, &mut paragraph);
            let level = (line.len() - line.trim_start().len()) / 2;
            blocks.push(block("item", level.min(4), mark, inline(words)));
        } else if text.is_empty() {
            finish(&mut blocks, &mut paragraph);
        } else if let Some(last) = blocks.last_mut().filter(|last| {
            // A line that is indented goes on with the item before it.
            last.kind == "item" && paragraph.is_empty() && line.starts_with(' ')
        }) {
            last.html = format!("{} {}", last.html, inline(text));
        } else {
            paragraph.push(text);
        }
    }
    // Somebody has forgotten to close it.
    if let Some(lines) = code {
        blocks.push(verbatim(&lines));
    }
    finish(&mut blocks, &mut paragraph);
    blocks
}

fn block(kind: &'static str, level: usize, mark: &str, html: String) -> Block {
    Block { kind, level, mark: mark.to_owned(), html }
}

/// Lines between two rows of ticks, as they are.
fn verbatim(lines: &[&str]) -> Block {
    block("code", 0, "", escape(&lines.join("\n")).replace('\n', "<br>"))
}

fn finish(blocks: &mut Vec<Block>, paragraph: &mut Vec<&str>) {
    if !paragraph.is_empty() {
        blocks.push(block("text", 0, "", inline(&paragraph.join(" "))));
        paragraph.clear();
    }
}

fn heading(line: &str) -> Option<(usize, &str)> {
    let level = line.bytes().take_while(|byte| *byte == b'#').count();
    let title = line[level..].strip_prefix(' ')?;
    (1..=6).contains(&level).then(|| (level, title.trim()))
}

fn item(line: &str) -> Option<(&str, &str)> {
    for bullet in ["- ", "* ", "+ "] {
        if let Some(words) = line.strip_prefix(bullet) {
            return Some(("", words.trim()));
        }
    }
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    let words = line[digits..].strip_prefix(". ")?;
    (1..=3).contains(&digits).then(|| (&line[..=digits], words.trim()))
}

/// Bold, italics and code; everything else as it is.
fn inline(text: &str) -> String {
    let mut html = String::new();
    let mut rest = text;
    'text: while let Some(first) = rest.chars().next() {
        for (mark, tag) in [("**", "b"), ("__", "b"), ("`", "tt"), ("*", "i"), ("_", "i")] {
            let Some(inside) = rest.strip_prefix(mark) else { continue };
            // An underscore in the middle of a word belongs to it.
            let within = mark.starts_with('_') && html.chars().next_back().is_some_and(char::is_alphanumeric);
            let end = inside.find(mark).filter(|end| *end > 0 && !within && !inside.starts_with(' '));
            if let Some(end) = end {
                let words = &inside[..end];
                let words = if tag == "tt" { escape(words) } else { inline(words) };
                html.extend(["<", tag, ">", &words, "</", tag, ">"]);
                rest = &inside[end + mark.len()..];
                continue 'text;
            }
        }
        html += &escape(&rest[..first.len_utf8()]);
        rest = &rest[first.len_utf8()..];
    }
    html
}

/// A single line of a page, for a comparison: without the marks at its beginning.
pub fn line(text: &str) -> String {
    let text = text.trim();
    match (heading(text), item(text)) {
        (Some((_, title)), _) => format!("<b>{}</b>", inline(title)),
        (_, Some(("", words))) => format!("• {}", inline(words)),
        (_, Some((mark, words))) => format!("{mark} {}", inline(words)),
        _ => inline(text),
    }
}

/// Text in which nothing is markup.
pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn html(page: &str) -> Vec<String> {
        blocks(page).into_iter().map(|block| block.html).collect()
    }

    #[test]
    fn a_page_becomes_headings_items_and_text() {
        let page = "# Garden\n\nLevel 12.\nThe bucket holds 11.\n\n- **Next:** beans\n  as soon as there are seeds\n  - or peas\n3. Water\n";
        let kinds: Vec<_> = blocks(page).iter().map(|block| (block.kind, block.level)).collect();
        assert_eq!(kinds, [("heading", 1), ("text", 0), ("item", 0), ("item", 1), ("item", 0)]);
        assert_eq!(html(page)[1], "Level 12. The bucket holds 11.");
        assert_eq!(html(page)[2], "<b>Next:</b> beans as soon as there are seeds");
        assert_eq!(blocks(page)[4].mark, "3.");
    }

    #[test]
    fn nothing_from_a_screen_becomes_markup_a_picture_or_a_link() {
        let hostile = "<img src=\"http://example.com/x.png\"> ![x](http://example.com/y.png) [here](http://example.com)";
        let shown = html(hostile).remove(0);
        assert!(!shown.contains("<img") && !shown.contains("<a"), "{shown}");
        assert!(shown.contains("&lt;img"));
        assert_eq!(html("`<b>` & **a<i>b**"), ["<tt>&lt;b&gt;</tt> &amp; <b>a&lt;i&gt;b</b>"]);
    }

    #[test]
    fn marks_that_mean_nothing_stay() {
        assert_eq!(html("2 * 3 * 4 and snake_case_name"), ["2 * 3 * 4 and snake_case_name"]);
        assert_eq!(html("**open"), ["**open"]);
        assert_eq!(html("_ü_ *日本*"), ["<i>ü</i> <i>日本</i>"]);
        assert_eq!(html("```\na < b\n  c"), ["a &lt; b<br>  c"]);
        assert_eq!(html("####### seven"), ["####### seven"]);
    }
}
