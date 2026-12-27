//! Letters: how wide they are, and their outlines.

use std::collections::HashMap;

use skrifa::{
    FontRef, GlyphId, MetadataProvider,
    instance::{LocationRef, Size},
    outline::{DrawSettings, OutlinePen},
};
use tiny_skia::{Path, PathBuilder};

const NUNITO: &[u8] = include_bytes!("../assets/fonts/Nunito-SemiBold.ttf");

/// The one font of the made-up phone.
pub struct Letters {
    font: FontRef<'static>,
    outlines: HashMap<GlyphId, Option<Path>>,
}

impl Letters {
    /// Reads the font.
    ///
    /// # Panics
    /// Never: the font is a part of the program and every test reads it.
    #[expect(clippy::expect_used, reason = "the font is a part of the program and every test reads it")]
    pub fn new() -> Self {
        let font = FontRef::new(NUNITO).expect("the font of the test kit is well-formed");
        Self { font, outlines: HashMap::new() }
    }

    /// How wide a line is with letters of this size.
    pub fn width(&self, text: &str, size: f32) -> f32 {
        text.chars().map(|letter| self.advance(letter, size)).sum()
    }

    /// How far it is from the beginning of a letter to the next one.
    pub fn advance(&self, letter: char, size: f32) -> f32 {
        let widths = self.font.glyph_metrics(Size::new(size), LocationRef::default());
        widths.advance_width(self.glyph(letter)).unwrap_or(0.0)
    }

    /// The outline of a letter with a size of 1, standing on zero. Spaces have none.
    pub fn outline(&mut self, letter: char) -> Option<&Path> {
        let glyph = self.glyph(letter);
        let font = &self.font;
        self.outlines
            .entry(glyph)
            .or_insert_with(|| {
                let mut pen = Pen(PathBuilder::new());
                let how = DrawSettings::unhinted(Size::new(1.0), LocationRef::default());
                font.outline_glyphs().get(glyph)?.draw(how, &mut pen).ok()?;
                pen.0.finish()
            })
            .as_ref()
    }

    /// Breaks a text into lines that are no wider than that.
    pub fn lines(&self, text: &str, size: f32, widest: f32) -> Vec<String> {
        let mut lines = vec![String::new()];
        for word in text.split_whitespace() {
            let line = lines.last().map_or("", String::as_str);
            let longer = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
            if self.width(&longer, size) <= widest || line.is_empty() {
                lines.pop();
                lines.push(longer);
            } else {
                lines.push(word.to_owned());
            }
        }
        lines
    }

    fn glyph(&self, letter: char) -> GlyphId {
        self.font.charmap().map(letter).unwrap_or_default()
    }
}

/// Turns the outline of a font, where up is up, into one of a picture, where up is less.
struct Pen(PathBuilder);

impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, -y);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, -y);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.0.quad_to(x1, -y1, x, -y);
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.0.cubic_to(x1, -y1, x2, -y2, x, -y);
    }

    fn close(&mut self) {
        self.0.close();
    }
}
