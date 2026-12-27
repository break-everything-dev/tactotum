//! Mosaic: a garden that is painted by the app itself. The list only knows that there is a canvas.

use serde_json::{Value, json};
use tactotum_core::screen::Rect;

use super::{App, Around, Touch};
use crate::{
    page::{Page, SCREEN, Spot},
    paint::Colour,
};

/// The state of the app.
#[derive(Default)]
pub struct Mosaic {
    inside: bool,
    watered: bool,
    harvested: bool,
}

impl App for Mosaic {
    fn package(&self) -> &'static str {
        "com.example.mosaic"
    }

    fn label(&self) -> &'static str {
        "Mosaic"
    }

    fn colour(&self) -> Colour {
        0x2f_7d5b
    }

    fn page(&self) -> Page {
        let mut page = Page::new(self.package(), "UnityPlayerActivity", self.colour());
        let spot =
            |key: &str, label: &str, (left, top): (i32, i32), (width, height): (i32, i32), colour| Spot {
                key: key.to_owned(),
                label: label.to_owned(),
                area: Rect { left, top, right: left + width, bottom: top + height },
                colour,
            };
        let spots = if self.inside {
            let bed = if self.watered { "Wet bed" } else { "Dry bed" };
            vec![
                spot("", bed, (140, 400), (800, 700), if self.watered { 0x3d_5a40 } else { 0xa9_8467 }),
                spot("water", "Water", (120, 1700), (380, 220), 0x2a_6fdb),
                spot("harvest", "Harvest", (580, 1700), (380, 220), 0xc7_7dff),
            ]
        } else {
            vec![
                spot("", "Mosaic", (190, 400), (700, 300), 0x2f_7d5b),
                spot("start", "Start", (290, 1500), (500, 240), 0xe0_7a5f),
            ]
        };
        page.canvas("", SCREEN.height, spots);
        page
    }

    fn touched(&mut self, touch: Touch<'_>, _around: &mut Around) {
        match touch {
            Touch::Tap("start") => self.inside = true,
            Touch::Tap("water") => self.watered = true,
            Touch::Tap("harvest") => self.harvested = true,
            _ => {}
        }
    }

    fn back(&mut self) -> bool {
        std::mem::take(&mut self.inside)
    }

    fn new_day(&mut self) {
        (self.inside, self.watered, self.harvested) = (false, false, false);
    }

    fn facts(&self) -> Value {
        json!({ "watered": self.watered, "harvested": self.harvested })
    }
}
