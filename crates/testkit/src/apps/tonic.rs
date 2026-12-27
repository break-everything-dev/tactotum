//! Tonic: music, with a picture that never stands still.

use serde_json::{Value, json};

use super::{App, Around, Touch};
use crate::{page::Page, paint::Colour};

const LISTS: [(&str, &str); 12] = [
    ("Morning coffee", "42 songs"),
    ("Rainy day", "18 songs"),
    ("Deep focus", "120 songs"),
    ("Road trip", "64 songs"),
    ("Cooking", "33 songs"),
    ("Running", "51 songs"),
    ("Old favourites", "200 songs"),
    ("New this week", "30 songs"),
    ("Sunday jazz", "24 songs"),
    ("Dinner with friends", "37 songs"),
    ("Long winter", "19 songs"),
    ("Evening calm", "27 songs"),
];

/// The state of the app.
#[derive(Default)]
pub struct Tonic {
    chosen: Option<usize>,
    playing: bool,
    open: bool,
    /// The first tab is open. The app comes back with it, even if it is opened afresh.
    home: bool,
    profile: bool,
}

impl App for Tonic {
    fn package(&self) -> &'static str {
        "com.example.tonic"
    }

    fn label(&self) -> &'static str {
        "Tonic"
    }

    fn colour(&self) -> Colour {
        0x1d_b46a
    }

    fn page(&self) -> Page {
        let mut page = Page::new(self.package(), "PlayerActivity", self.colour());
        page.dark();
        if self.profile {
            page.bar("Sign in", true);
            page.text("message", "Sign in to keep your playlists.");
            page.field("email", "E-mail address", "");
            page.secret_field("password", "Password");
            page.button("sign_in", "Sign in");
            return page;
        }
        if let Some((name, _)) = self.chosen.filter(|_| self.open).and_then(|index| LISTS.get(index)) {
            page.bar(name, true);
            page.canvas("waves", 900, Vec::new());
            page.text("song", "Song 1 of the list");
            page.button("play", if self.playing { "Pause" } else { "Play" });
            page.buttons(&[("previous", "Previous"), ("next", "Next")]);
        } else if self.home {
            page.bar("Home", false).action("search", "Search");
            page.heading("Good evening");
            page.text("empty", "What you have heard lately will be here.");
        } else {
            page.bar("Library", false).action("search", "Search");
            page.heading("Playlists");
            for (name, songs) in LISTS {
                page.row(&format!("playlist:{name}"), name, songs);
            }
        }
        page.tab("home", "Home", self.home);
        page.tab("library", "Library", !self.home).tab("profile", "Profile", false);
        page
    }

    fn touched(&mut self, touch: Touch<'_>, around: &mut Around) {
        match touch {
            Touch::Tap("play") => self.playing = !self.playing,
            Touch::Tap("profile") => self.profile = true,
            Touch::Tap("back") => {
                self.back();
            }
            Touch::Tap(tab @ ("home" | "library")) => {
                self.open = false;
                self.home = tab == "home";
            }
            Touch::Tap(key) => {
                if let Some(name) = key.strip_prefix("playlist:") {
                    let chosen = LISTS.iter().position(|(list, _)| *list == name);
                    if chosen != self.chosen {
                        self.playing = false;
                    }
                    self.chosen = chosen;
                    self.open = true;
                    around.loads = 250;
                }
            }
            Touch::Hold(_) | Touch::Write(..) | Touch::Enter(_) => {}
        }
    }

    fn back(&mut self) -> bool {
        std::mem::take(&mut self.profile) || std::mem::take(&mut self.open)
    }

    fn restless(&self) -> bool {
        self.open && self.playing
    }

    fn facts(&self) -> Value {
        let list = self.chosen.and_then(|index| LISTS.get(index)).map(|(name, _)| *name);
        json!({ "playlist": list, "playing": self.playing })
    }
}
