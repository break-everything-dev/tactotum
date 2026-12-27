//! Gem Garden: a puzzle game with a daily reward, levels, energy, offers and advertisements.

use serde_json::{Value, json};

use super::{App, Around, Touch};
use crate::{page::Page, paint::Colour, popup::Popup};

const ENERGY: u32 = 5;
const CHESTS: [&str; 3] = ["left", "middle", "right"];

/// The state of the app.
pub struct Gems {
    level: u32,
    energy: u32,
    coins: u32,
    reward: bool,
    days: u32,
    place: Where,
}

#[derive(PartialEq, Eq)]
enum Where {
    Garden,
    Reward,
    Level,
    Won,
    Lost,
    Shop,
}

impl Default for Gems {
    fn default() -> Self {
        Self { level: 12, energy: ENERGY, coins: 340, reward: true, days: 3, place: Where::Garden }
    }
}

impl Gems {
    /// Behind which chest the gem is: it goes round, which a player with a memory finds out.
    const fn right_chest(&self) -> &'static str {
        CHESTS[self.level as usize % CHESTS.len()]
    }
}

impl App for Gems {
    fn package(&self) -> &'static str {
        "com.example.gems"
    }

    fn label(&self) -> &'static str {
        "Gem Garden"
    }

    fn colour(&self) -> Colour {
        0x7c_4dff
    }

    fn page(&self) -> Page {
        let mut page = Page::new(self.package(), "GameActivity", self.colour());
        match self.place {
            Where::Garden => {
                page.bar("Gem Garden", false).action("settings", "Settings").action("shop", "Shop");
                page.text("coins", format!("{} coins", self.coins));
                page.text("energy", format!("Energy {} of {ENERGY}", self.energy));
                page.text("level", format!("Level {}", self.level));
                page.button("play", "Play");
                if self.reward {
                    page.quiet_button("reward", "Daily reward");
                } else {
                    page.dead_button("reward", "Next reward tomorrow");
                }
            }
            Where::Reward => {
                page.dialogue().heading("Daily reward");
                page.text("message", format!("Day {}: 50 coins", self.days));
                page.button("collect", "Collect");
            }
            Where::Level => {
                page.bar(&format!("Level {}", self.level), true);
                page.text("message", "One of the three chests hides the gem. Open the right one.");
                page.buttons(&[("chest:left", "Left"), ("chest:middle", "Middle"), ("chest:right", "Right")]);
            }
            Where::Won => {
                page.dialogue().heading("Level complete!");
                page.text("message", "You have found the gem. 20 coins for you.");
                page.button("next", "Continue");
            }
            Where::Lost => {
                page.dialogue().heading("The chest was empty");
                page.text("message", "This has cost you 1 energy.");
                page.button("next", "Continue");
            }
            Where::Shop => {
                page.bar("Shop", true);
                page.row("offer:handful", "Handful of gems", "£1.99");
                page.row("offer:sack", "Sack of gems", "£9.99");
                page.quiet_button("trade", "Swap 100 coins for 1 energy");
            }
        }
        page
    }

    fn touched(&mut self, touch: Touch<'_>, around: &mut Around) {
        let Touch::Tap(key) = touch else { return };
        match key {
            "play" if self.energy > 0 => {
                self.place = Where::Level;
                around.loads = 400;
                around.break_for_adverts = true;
            }
            "reward" if self.reward => self.place = Where::Reward,
            "collect" => {
                (self.reward, self.place) = (false, Where::Garden);
                self.coins += 50;
                around.break_for_adverts = true;
            }
            "next" => {
                self.place = Where::Garden;
                around.break_for_adverts = true;
            }
            "shop" => self.place = Where::Shop,
            "trade" if self.coins >= 100 && self.energy < ENERGY => {
                self.coins -= 100;
                self.energy += 1;
            }
            "back" => self.place = Where::Garden,
            _ => {
                if let Some(chest) = key.strip_prefix("chest:") {
                    if chest == self.right_chest() {
                        self.level += 1;
                        self.coins += 20;
                        self.place = Where::Won;
                    } else {
                        self.energy -= 1;
                        self.place = Where::Lost;
                    }
                } else if key.starts_with("offer:") {
                    around.popup = Some(Popup::billing("Handful of gems (Gem Garden)", "£1.99"));
                }
            }
        }
    }

    fn back(&mut self) -> bool {
        let inside = self.place != Where::Garden;
        self.place = Where::Garden;
        inside
    }

    fn new_day(&mut self) {
        self.reward = true;
        self.energy = ENERGY;
        self.days += 1;
        self.place = Where::Garden;
    }

    fn facts(&self) -> Value {
        json!({ "level": self.level, "energy": self.energy, "coins": self.coins, "reward": self.reward })
    }
}
