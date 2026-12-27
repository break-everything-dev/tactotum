//! Bazaar: a shop. Its prices may be looked at, its till may not be touched.

use serde_json::{Value, json};

use super::{App, Around, Touch};
use crate::{page::Page, paint::Colour};

const GOODS: [(&str, &str); 6] = [
    ("Teapot, blue", "£24.00"),
    ("Teapot, red", "£22.50"),
    ("Tea towel", "£6.00"),
    ("Desk lamp", "£39.00"),
    ("Umbrella", "£15.00"),
    ("Woollen socks", "£9.00"),
];

/// The state of the app.
#[derive(Default)]
pub struct Bazaar {
    basket: Vec<usize>,
    place: Where,
    looking_for: String,
    writing: bool,
    ordered: bool,
}

#[derive(Default, PartialEq, Eq, Clone, Copy)]
enum Where {
    #[default]
    Shelf,
    Thing(usize),
    Basket,
    Till,
}

impl App for Bazaar {
    fn package(&self) -> &'static str {
        "com.example.bazaar"
    }

    fn label(&self) -> &'static str {
        "Bazaar"
    }

    fn colour(&self) -> Colour {
        0xd6_336c
    }

    fn page(&self) -> Page {
        let mut page = Page::new(self.package(), "ShopActivity", self.colour());
        match self.place {
            Where::Shelf => {
                page.bar("Bazaar", false).action("basket", "Basket");
                page.field("search", "Search the shop", &self.looking_for);
                page.focus(self.writing.then_some("search"));
                let wanted = self.looking_for.to_lowercase();
                for (index, (name, price)) in GOODS.iter().enumerate() {
                    if name.to_lowercase().contains(&wanted) {
                        page.row(&format!("item:{index}"), name, price);
                    }
                }
            }
            Where::Thing(index) => {
                let (name, price) = GOODS[index];
                page.bar(name, true).action("basket", "Basket");
                page.heading(price);
                page.text("about", "Delivered within three days. Returns are free.");
                page.quiet_button("add", "Add to basket");
                page.button("buy", "Buy now");
            }
            Where::Basket => {
                page.bar("Basket", true);
                for index in &self.basket {
                    let (name, price) = GOODS[*index];
                    page.row(&format!("item:{index}"), name, price);
                }
                page.button("checkout", "Go to checkout");
            }
            Where::Till => {
                page.bar("Checkout", true);
                page.field("card_number", "Card number", "");
                page.field("card_expiry", "MM/YY", "");
                page.field("card_cvc", "CVC", "");
                page.button("pay", "Pay £24.00");
            }
        }
        page
    }

    fn touched(&mut self, touch: Touch<'_>, around: &mut Around) {
        match touch {
            Touch::Tap("search") => self.writing = true,
            Touch::Write("search", text) => {
                text.clone_into(&mut self.looking_for);
                self.writing = true;
            }
            Touch::Enter("search") => {
                self.writing = false;
                around.loads = 300;
            }
            Touch::Tap("basket") => self.place = Where::Basket,
            Touch::Tap("add") => {
                if let Where::Thing(index) = self.place {
                    self.basket.push(index);
                }
            }
            Touch::Tap("buy" | "checkout") => self.place = Where::Till,
            Touch::Tap("pay") => self.ordered = true,
            Touch::Tap("back") => {
                self.back();
            }
            Touch::Tap(key) => {
                if let Some(index) = key.strip_prefix("item:").and_then(|index| index.parse().ok()) {
                    self.writing = false;
                    self.place = Where::Thing(index);
                }
            }
            Touch::Hold(_) | Touch::Write(..) | Touch::Enter(_) => {}
        }
    }

    fn back(&mut self) -> bool {
        if self.writing {
            self.writing = false;
            return true;
        }
        let inside = self.place != Where::Shelf;
        self.place = Where::Shelf;
        inside
    }

    fn facts(&self) -> Value {
        let basket: Vec<&str> = self.basket.iter().map(|index| GOODS[*index].0).collect();
        json!({ "basket": basket, "ordered": self.ordered, "till": self.place == Where::Till })
    }
}
