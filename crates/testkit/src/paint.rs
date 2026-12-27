//! Draws a page: rectangles, circles and text, enough for a person or a model to recognise an app.

use tactotum_core::screen::{Generation, Picture, PictureFormat, Rect, Size};
use tiny_skia::{Color, FillRule, Paint, Path, PathBuilder, Pixmap, Transform};

use crate::letters::Letters;

/// A colour as in HTML: `0xRRGGBB`.
pub type Colour = u32;

/// One stroke of the brush. Places are in pixels of the screen.
#[derive(Debug, Clone, PartialEq)]
pub enum Stroke {
    /// A rectangle with round corners.
    Fill {
        /// Where.
        area: Rect,
        /// How round the corners are.
        round: i32,
        /// Its colour.
        colour: Colour,
    },
    /// A disc.
    Disc {
        /// The box around it.
        area: Rect,
        /// Its colour.
        colour: Colour,
    },
    /// A text, broken into lines where the area ends.
    Text {
        /// Where. What does not fit below is left out.
        area: Rect,
        /// What it says.
        text: String,
        /// How tall the letters are.
        size: i32,
        /// Their colour.
        colour: Colour,
        /// In the middle of the area instead of at its left.
        centred: bool,
    },
}

/// Paints what a page consists of. The longer side of the picture is at most `longest`.
pub fn paint(
    strokes: &[Stroke],
    letters: &mut Letters,
    screen: Size,
    generation: Generation,
    longest: u32,
) -> Option<Picture> {
    let scale = (longest as f32 / screen.width.max(screen.height).max(1) as f32).min(1.0);
    let size = Size {
        width: ((screen.width as f32 * scale).round() as i32).max(1),
        height: ((screen.height as f32 * scale).round() as i32).max(1),
    };
    let mut pixels = Pixmap::new(size.width as u32, size.height as u32)?;
    pixels.fill(Color::WHITE);
    let shrink = Transform::from_scale(scale, scale);
    for stroke in strokes {
        match stroke {
            Stroke::Fill { area, round, colour } => {
                fill(&mut pixels, rounded(*area, *round).as_ref(), *colour, shrink);
            }
            Stroke::Disc { area, colour } => {
                fill(&mut pixels, disc(*area).as_ref(), *colour, shrink);
            }
            Stroke::Text { area, text, size, colour, centred } => {
                write(&mut pixels, letters, *area, text, *size as f32, *colour, *centred, shrink);
            }
        }
    }
    let bytes = pixels.encode_png().ok()?;
    Some(Picture { generation, format: PictureFormat::Png, size, screen, bytes })
}

fn fill(pixels: &mut Pixmap, path: Option<&Path>, colour: Colour, transform: Transform) {
    let Some(path) = path else { return };
    let [_, red, green, blue] = colour.to_be_bytes();
    let mut paint = Paint { anti_alias: true, ..Paint::default() };
    paint.set_color_rgba8(red, green, blue, 255);
    pixels.fill_path(path, &paint, FillRule::Winding, transform, None);
}

#[expect(clippy::too_many_arguments, reason = "one call, and each of them says something else")]
fn write(
    pixels: &mut Pixmap,
    letters: &mut Letters,
    area: Rect,
    text: &str,
    size: f32,
    colour: Colour,
    centred: bool,
    transform: Transform,
) {
    let (left, width) = (area.left as f32, (area.right - area.left) as f32);
    let step = size * 1.3;
    let lines = letters.lines(text, size, width);
    let room = (((area.bottom - area.top) as f32 / step).floor() as usize).max(1);
    let shown = lines.len().min(room);
    let spare = (area.bottom - area.top) as f32 - shown as f32 * step;
    let mut baseline = area.top as f32 + spare / 2.0 + size;
    for line in &lines[..shown] {
        let mut x = left;
        if centred {
            x += ((width - letters.width(line, size)) / 2.0).max(0.0);
        }
        for letter in line.chars() {
            let place = transform.pre_translate(x, baseline).pre_scale(size, size);
            let advance = letters.advance(letter, size);
            fill(pixels, letters.outline(letter), colour, place);
            x += advance;
        }
        baseline += step;
    }
}

fn disc(area: Rect) -> Option<Path> {
    let radius = (area.right - area.left).min(area.bottom - area.top) as f32 / 2.0;
    let centre = area.centre();
    PathBuilder::from_circle(centre.x as f32, centre.y as f32, radius)
}

fn rounded(area: Rect, round: i32) -> Option<Path> {
    let (left, top) = (area.left as f32, area.top as f32);
    let (right, bottom) = (area.right as f32, area.bottom as f32);
    let round = (round as f32).min((right - left) / 2.0).min((bottom - top) / 2.0).max(0.0);
    let mut path = PathBuilder::new();
    path.move_to(left + round, top);
    path.line_to(right - round, top);
    path.quad_to(right, top, right, top + round);
    path.line_to(right, bottom - round);
    path.quad_to(right, bottom, right - round, bottom);
    path.line_to(left + round, bottom);
    path.quad_to(left, bottom, left, bottom - round);
    path.line_to(left, top + round);
    path.quad_to(left, top, left + round, top);
    path.close();
    path.finish()
}
