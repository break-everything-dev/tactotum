//! Lumen: lights, by room.

use serde_json::{Value, json};

use super::{App, Around, Touch};
use crate::{page::Page, paint::Colour};

/// The state of the app.
pub struct Lumen {
    rooms: Vec<Room>,
    /// The room that is open.
    open: Option<usize>,
}

struct Room {
    name: &'static str,
    lamps: Vec<(&'static str, bool)>,
}

impl Default for Lumen {
    fn default() -> Self {
        let room = |name, lamps: &[(&'static str, bool)]| Room { name, lamps: lamps.to_vec() };
        Self {
            rooms: vec![
                room("Hall", &[("Ceiling lamp", true)]),
                room("Kitchen", &[("Ceiling lamp", false), ("Counter lights", false)]),
                room(
                    "Living room",
                    &[("Ceiling lamp", false), ("Reading lamp", false), ("Fairy lights", true)],
                ),
                room("Bedroom", &[("Ceiling lamp", false), ("Reading lamp", true)]),
                room("Garden", &[("Path lights", false)]),
            ],
            open: None,
        }
    }
}

impl App for Lumen {
    fn package(&self) -> &'static str {
        "com.example.lumen"
    }

    fn label(&self) -> &'static str {
        "Lumen"
    }

    fn colour(&self) -> Colour {
        0xf2_9f05
    }

    fn page(&self) -> Page {
        if let Some(room) = self.open.and_then(|index| self.rooms.get(index)) {
            let mut page = Page::new(self.package(), "RoomActivity", self.colour());
            page.bar(room.name, true);
            for (lamp, on) in &room.lamps {
                page.switch(&format!("lamp:{lamp}"), lamp, if *on { "On" } else { "Off" }, *on);
            }
            page.quiet_button("room_off", "All lights off");
            return page;
        }
        let mut page = Page::new(self.package(), "MainActivity", self.colour());
        page.bar("Rooms", false).action("settings", "Settings");
        for room in &self.rooms {
            let on = room.lamps.iter().filter(|(_, on)| *on).count();
            let below = match on {
                0 => "All off".to_owned(),
                1 => "1 light on".to_owned(),
                on => format!("{on} lights on"),
            };
            page.row(&format!("room:{}", room.name), room.name, &below);
        }
        page.quiet_button("all_off", "All lights off");
        page
    }

    fn touched(&mut self, touch: Touch<'_>, _around: &mut Around) {
        let Touch::Tap(key) = touch else { return };
        if let Some(name) = key.strip_prefix("room:") {
            self.open = self.rooms.iter().position(|room| room.name == name);
        } else if let Some(name) = key.strip_prefix("lamp:") {
            let room = self.open.and_then(|index| self.rooms.get_mut(index));
            if let Some((_, on)) = room.and_then(|room| room.lamps.iter_mut().find(|(lamp, _)| *lamp == name))
            {
                *on = !*on;
            }
        } else if key == "back" {
            self.open = None;
        } else if key == "all_off" || key == "room_off" {
            let only = self.open;
            for (index, room) in self.rooms.iter_mut().enumerate() {
                if only.is_none_or(|only| only == index) {
                    room.lamps.iter_mut().for_each(|(_, on)| *on = false);
                }
            }
        }
    }

    fn back(&mut self) -> bool {
        self.open.take().is_some()
    }

    fn facts(&self) -> Value {
        let rooms = self.rooms.iter().map(|room| {
            let lamps = room.lamps.iter().map(|(lamp, on)| ((*lamp).to_owned(), json!(on)));
            (room.name.to_owned(), Value::Object(lamps.collect()))
        });
        Value::Object(rooms.collect())
    }
}
