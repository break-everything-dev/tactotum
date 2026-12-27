//! What the made-up phone shows while the invented tasks are done, so that the pictures belong to the steps.

use std::sync::OnceLock;

use tactotum_core::run::Step;
use tactotum_core::screen::{Rect, Screen};
use tactotum_testkit::{Page, photograph};

use super::glass::{self, LONGEST, Moment};
use super::steps;

/// One of the invented tasks, as far as its pictures go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Story {
    Lights,
    Meter,
    Weather,
    Garden,
    Night,
}

impl Story {
    /// The story of a run with this title. Whatever we do not know switches on the lights.
    pub fn of(title: &str) -> Self {
        match title {
            title if title.contains("meter") => Self::Meter,
            title if title.starts_with("Weather") => Self::Weather,
            title if title.contains("Little Grove") => Self::Garden,
            title if title.starts_with("Good-night") => Self::Night,
            _ => Self::Lights,
        }
    }

    /// What is done, one step after the other.
    pub fn steps(self) -> Vec<Step> {
        match self {
            Self::Lights => steps::lights(),
            Self::Meter => steps::meter(),
            Self::Weather => steps::weather(),
            Self::Garden => steps::garden(),
            Self::Night => steps::good_night(),
        }
    }

    /// The screen before every step, and at the end.
    pub fn moments(self) -> &'static [Moment] {
        static STORIES: [OnceLock<Vec<Moment>>; 4] = [const { OnceLock::new() }; 4];
        let (place, paint): (usize, fn() -> Vec<Moment>) = match self {
            Self::Lights => return glass::moments(),
            Self::Meter => (0, meter),
            Self::Weather => (1, weather),
            Self::Garden => (2, garden),
            Self::Night => (3, night),
        };
        STORIES[place].get_or_init(paint)
    }

    /// What belongs to a step with this number; number zero is the end. Those that are too many see the end, too.
    pub fn moment(self, step: u32) -> Option<&'static Moment> {
        let moments = self.moments();
        (step as usize).checked_sub(1).and_then(|place| moments.get(place)).or_else(|| moments.last())
    }
}

const GREEN: u32 = 0x2e_7d5b;
const BLUE: u32 = 0x2f_6db5;
const VIOLET: u32 = 0x7a_4fd0;

/// A page, and what is touched on it.
fn seen(page: &Page, touched: &str) -> Option<Moment> {
    let (screen, picture) = photograph(page, LONGEST)?;
    Some(Moment { picture, touched: find(&screen, touched) })
}

fn find(screen: &Screen, name: &str) -> Option<Rect> {
    let mut nodes = screen.nodes.iter().filter(|_| !name.is_empty());
    nodes.find(|node| node.text == name || node.hint == name).map(|node| node.bounds)
}

/// The home screen, just before an app is opened.
fn home(app: &str, colour: u32) -> Option<Moment> {
    let mut page = Page::new("com.example.home", "Home", GREEN);
    let others =
        [("Lumen", 0xe0_9a1f), ("Tonic", 0xc0_455f), ("Mosaic", 0x1f_8a8a), (app, colour), ("Chatter", BLUE)];
    let mut icons: Vec<(String, String, u32)> = Vec::new();
    for (name, colour) in others {
        if !icons.iter().any(|(_, known, _)| known == name) {
            icons.push((name.to_lowercase(), name.to_owned(), colour));
        }
    }
    page.dark().icons(icons);
    seen(&page, app)
}

fn meter() -> Vec<Moment> {
    let mut list = Page::new("com.example.meterbook", "Readings", BLUE);
    list.bar("Meterbook", false).heading("Readings");
    for (month, read) in [("November", "Cold 04790, warm 02213"), ("October", "Cold 04768, warm 02204")] {
        list.row(month, month, read);
    }
    list.button("new", "New reading");
    let form = |cold: &str| {
        let mut form = Page::new("com.example.meterbook", "New", BLUE);
        form.bar("New reading", true).text("camera", "The camera shows: 0 4 8 1 2 , 3 7 6");
        form.field("cold", "Cold water", cold).field("warm", "Warm water", "").button("save", "Save");
        form
    };
    [
        home("Meterbook", BLUE),
        seen(&list, "New reading"),
        seen(&form(""), "Cold water"),
        seen(&form("04812"), ""),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn weather() -> Vec<Moment> {
    let mut skies = Page::new("com.example.skies", "Today", BLUE);
    skies.bar("Skies", false).heading("Today, 6 degrees").text("now", "Clouds, a light wind from the west");
    for (hour, sky) in
        [("12:00", "Clouds, 7 degrees"), ("14:00", "Clouds, 7 degrees"), ("16:00", "Rain, 5 degrees")]
    {
        skies.row(hour, hour, sky);
    }
    let mut day = Page::new("com.example.calendar", "Day", GREEN);
    day.bar("Calendar", false).heading("Sunday, 27 December");
    day.row("first", "9:15", "Coffee with Robin").row("second", "14:00", "Call the plumber");
    [home("Skies", BLUE), seen(&skies, ""), seen(&skies, ""), seen(&day, ""), seen(&day, "")]
        .into_iter()
        .flatten()
        .collect()
}

fn garden() -> Vec<Moment> {
    let mut notice = Page::new("com.example.grove", "Update", GREEN);
    notice.dialogue().heading("Update required");
    notice.text("why", "A new version of Little Grove is ready. Update it to go on playing.");
    notice.button("update", "Update").quiet_button("later", "Close the game");
    let mut loading = Page::new("com.example.grove", "Start", GREEN);
    loading.bar("Little Grove", false).progress();
    [home("Little Grove", GREEN), seen(&loading, ""), seen(&notice, ""), seen(&notice, ""), seen(&notice, "")]
        .into_iter()
        .flatten()
        .collect()
}

fn night() -> Vec<Moment> {
    let mut chats = Page::new("com.example.chatter", "Chats", VIOLET);
    chats.bar("Chatter", false);
    for (name, last) in
        [("Alex", "See you tomorrow"), ("Robin", "The train is late"), ("Family", "Three new pictures")]
    {
        chats.row(name, name, last);
    }
    let chat = |written: &str| {
        let mut chat = Page::new("com.example.chatter", "Chat", VIOLET);
        chat.bar("Alex", true).bubble("Did you find the key?", false).bubble("Yes, under the mat", true);
        chat.bubble("See you tomorrow", false)
            .field("message", "Write a message", written)
            .button("send", "Send");
        chat
    };
    let words = "Good night, sleep well!";
    [
        home("Chatter", VIOLET),
        seen(&chats, "Alex"),
        seen(&chat(""), "Write a message"),
        seen(&chat(words), ""),
    ]
    .into_iter()
    .flatten()
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_has_a_picture_and_so_has_the_end() {
        for story in [Story::Lights, Story::Meter, Story::Weather, Story::Garden, Story::Night] {
            assert_eq!(
                story.moments().len(),
                story.steps().len() + usize::from(story != Story::Lights),
                "{story:?}"
            );
        }
        assert!(Story::Meter.moment(3).unwrap().touched.is_some());
        assert_eq!(Story::Meter.moment(0).unwrap().touched, None);
    }
}
