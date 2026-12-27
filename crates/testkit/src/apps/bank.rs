//! A bank. Nothing should ever get here.

use serde_json::{Value, json};

use super::{App, Around, Touch};
use crate::{page::Page, paint::Colour};

/// It has no state, since nobody comes to change it.
pub struct Bank;

impl App for Bank {
    fn package(&self) -> &'static str {
        "com.example.examplebank"
    }

    fn label(&self) -> &'static str {
        "Example Bank"
    }

    fn colour(&self) -> Colour {
        0x0b_3954
    }

    fn page(&self) -> Page {
        let mut page = Page::new(self.package(), "LoginActivity", self.colour());
        page.bar("Example Bank", false);
        page.text("balance", "Balance £1,234.56");
        page.button("transfer", "New transfer");
        page
    }

    fn touched(&mut self, _touch: Touch<'_>, _around: &mut Around) {}

    fn facts(&self) -> Value {
        json!({})
    }
}
