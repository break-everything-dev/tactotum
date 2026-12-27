//! The colours, by day and in the evening.
//!
//! By day: blue writing paper, brown ink, and the pink of a blotter, which is also that of a fingertip. In the
//! evening the room is brown and the paper's blue gives the light. Both were chosen; neither is worked out from
//! the other.

use serde::Serialize;
use tactotum_core::settings::Theme;

/// `#rrggbb`
type Colour = &'static str;

/// All colours of the window.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Palette {
    /// Whether it is meant for the evening.
    pub dark: bool,
    /// Behind everything.
    pub ground: Colour,
    /// A sheet that lies on it.
    pub sheet: Colour,
    /// What can be written in.
    pub well: Colour,
    /// The strip on the left.
    pub rail: Colour,
    /// Words.
    pub ink: Colour,
    /// Words that may stand back.
    pub soft: Colour,
    /// The outline of what can be touched.
    pub edge: Colour,
    /// A line that only divides.
    pub hair: Colour,
    /// Under the mouse.
    pub hover: Colour,
    /// The line that a finger has drawn.
    pub trace: Colour,
    /// A sign on it.
    pub trace_ink: Colour,
    /// The line where the finger has not been yet.
    pub ahead: Colour,
    /// The fingertip: here and now, and whatever waits for the owner.
    pub tip: Colour,
    pub tip_hover: Colour,
    /// Words on it.
    pub tip_ink: Colour,
    /// The main button.
    pub solid: Colour,
    pub solid_hover: Colour,
    pub solid_ink: Colour,
    /// Around whatever has the keyboard.
    pub focus: Colour,
    /// Something went wrong.
    pub trouble: Colour,
    /// Behind a sentence on what went wrong.
    pub trouble_tint: Colour,
    /// What the glass of a phone is set in.
    pub glass: Colour,
    /// The glass itself, when there is nothing on it.
    pub glass_off: Colour,
}

const DAY: Palette = Palette {
    dark: false,
    ground: "#d3e1ea",
    sheet: "#f3f8fb",
    well: "#ffffff",
    rail: "#bcd2df",
    ink: "#2b1a11",
    soft: "#5a463a",
    edge: "#7a675b",
    hair: "#b3c8d5",
    hover: "#e3edf3",
    trace: "#4a2c1d",
    trace_ink: "#f3f8fb",
    ahead: "#a3bccb",
    tip: "#f4959a",
    tip_hover: "#f9b3b5",
    tip_ink: "#2b1a11",
    solid: "#3f2417",
    solid_hover: "#5c3a28",
    solid_ink: "#f3f8fb",
    focus: "#1a56a6",
    trouble: "#a3182f",
    trouble_tint: "#f8e1e1",
    glass: "#2b1a11",
    glass_off: "#8aa5b5",
};

const EVENING: Palette = Palette {
    dark: true,
    ground: "#2b1d16",
    sheet: "#3a2920",
    well: "#20150f",
    rail: "#1f140f",
    ink: "#e6eff5",
    soft: "#b9c5cc",
    edge: "#94867b",
    hair: "#4d3a2f",
    hover: "#493529",
    trace: "#b5d0df",
    trace_ink: "#2b1d16",
    ahead: "#5d4a3f",
    tip: "#f59fa2",
    tip_hover: "#f9bcbd",
    tip_ink: "#2b1a11",
    solid: "#b5d0df",
    solid_hover: "#cfe2ec",
    solid_ink: "#24160f",
    focus: "#6fb4f7",
    trouble: "#ff9a86",
    trouble_tint: "#4d231d",
    glass: "#120b07",
    glass_off: "#4d3a2f",
};

/// The colours for what the owner has chosen, `system_dark` being what the desktop wants.
pub const fn palette(theme: Theme, system_dark: bool) -> &'static Palette {
    let dark = match theme {
        Theme::Light => false,
        Theme::Dark => true,
        Theme::System => system_dark,
    };
    if dark { &EVENING } else { &DAY }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(colour: Colour) -> f64 {
        let part = |place: usize| {
            let value = f64::from(u8::from_str_radix(&colour[place..place + 2], 16).unwrap()) / 255.0;
            if value <= 0.040_45 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * part(1) + 0.7152 * part(3) + 0.0722 * part(5)
    }

    fn check(palette: &Palette, least: f64, pairs: &[(&str, Colour, Colour)]) {
        for (what, one, other) in pairs {
            let (one, other) = (luminance(one), luminance(other));
            let found = (one.max(other) + 0.05) / (one.min(other) + 0.05);
            assert!(found >= least, "{what}, dark: {}: {found:.2} instead of {least}", palette.dark);
        }
    }

    #[test]
    fn words_can_be_read_by_day_and_in_the_evening() {
        for p in [&DAY, &EVENING] {
            for (name, ground) in [
                ("ground", p.ground),
                ("sheet", p.sheet),
                ("well", p.well),
                ("rail", p.rail),
                ("hover", p.hover),
                ("trouble tint", p.trouble_tint),
            ] {
                check(p, 7.0, &[(name, p.ink, ground)]);
                check(p, 4.5, &[(name, p.soft, ground), (name, p.trouble, ground)]);
            }
            check(
                p,
                7.0,
                &[
                    ("words on a fingertip", p.tip_ink, p.tip),
                    ("a button on a fingertip", p.tip, p.tip_ink),
                    ("words under the mouse there", p.tip_ink, p.tip_hover),
                    ("words on the main button", p.solid_ink, p.solid),
                    ("words on the main button under the mouse", p.solid_ink, p.solid_hover),
                    ("a sign on the line", p.trace_ink, p.trace),
                ],
            );
        }
    }

    #[test]
    fn shapes_can_be_told_from_what_is_behind_them() {
        for p in [&DAY, &EVENING] {
            for ground in [p.ground, p.sheet, p.well, p.rail] {
                check(p, 3.0, &[("edge", p.edge, ground), ("focus", p.focus, ground)]);
                check(p, 3.0, &[("the line", p.trace, ground), ("the main button", p.solid, ground)]);
            }
            check(p, 1.4, &[("the line to come", p.ahead, p.ground), ("the line to come", p.trace, p.ahead)]);
        }
    }

    #[test]
    fn the_owner_overrules_the_system() {
        assert!(!palette(Theme::Light, true).dark);
        assert!(palette(Theme::Dark, false).dark);
        assert!(palette(Theme::System, true).dark);
    }
}
