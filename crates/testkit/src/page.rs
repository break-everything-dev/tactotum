//! What an app shows: described in blocks, laid out as Android would, and drawn.

use tactotum_core::screen::{Generation, Picture, Rect, Screen, Size};

use crate::{
    dress::Dress,
    layout::Layout,
    letters::Letters,
    paint::{Colour, Stroke, paint},
};

/// How large the made-up phone's screen is.
pub const SCREEN: Size = Size { width: 1080, height: 2400 };

/// A page while it is being described.
///
/// Every thing that can be touched has a key, by which the app will be told about it. What stands before a colon
/// in the key is also its name in the list: `room:Kitchen` is called `room`.
#[derive(Debug, Clone)]
pub struct Page {
    pub(crate) package: String,
    pub(crate) activity: String,
    pub(crate) accent: Colour,
    pub(crate) title: Option<(String, bool)>,
    pub(crate) actions: Vec<(String, String)>,
    pub(crate) tabs: Vec<(String, String, bool)>,
    pub(crate) blocks: Vec<Block>,
    pub(crate) focus: Option<String>,
    pub(crate) dialogue: bool,
    pub(crate) dark: bool,
}

/// A part of a page. The blocks of a page lie below each other.
#[derive(Debug, Clone)]
pub enum Block {
    Heading(String),
    Text { key: String, text: String },
    Button { key: String, label: String, strong: bool, enabled: bool },
    Row { key: String, title: String, below: String, switch: Option<bool> },
    Field { key: String, hint: String, text: String, secret: bool },
    Bubble { text: String, mine: bool },
    Icons(Vec<(String, String, Colour)>),
    Buttons(Vec<(String, String)>),
    Canvas { key: String, height: i32, spots: Vec<Spot> },
    Progress,
}

/// Something in a canvas that only a picture shows.
#[derive(Debug, Clone)]
pub struct Spot {
    /// By which the app is told that it was touched. Empty: nothing happens.
    pub key: String,
    /// What is written on it.
    pub label: String,
    /// Where, counted from the upper left corner of the canvas.
    pub area: Rect,
    /// Its colour.
    pub colour: Colour,
}

/// A page as it can be looked at and touched.
#[derive(Debug, Clone, Default)]
pub struct Drawn {
    /// The list.
    pub screen: Screen,
    /// For each node by which key its app knows it. Empty if it does nothing.
    pub keys: Vec<String>,
    /// What is only in the picture.
    pub spots: Vec<(Rect, String)>,
    /// The picture.
    pub strokes: Vec<Stroke>,
    /// By how many pixels the page can be scrolled at most.
    pub overflow: i32,
}

impl Page {
    /// An empty page of an app.
    pub fn new(package: &str, activity: &str, accent: Colour) -> Self {
        Self {
            package: package.to_owned(),
            activity: format!("{package}.{activity}"),
            accent,
            title: None,
            actions: Vec::new(),
            tabs: Vec::new(),
            blocks: Vec::new(),
            focus: None,
            dialogue: false,
            dark: false,
        }
    }

    /// The bar at the top. `back` puts an arrow into it.
    pub fn bar(&mut self, title: &str, back: bool) -> &mut Self {
        self.title = Some((title.to_owned(), back));
        self
    }

    /// A small picture in the bar that can be tapped. It has no text, only a description.
    pub fn action(&mut self, key: &str, description: &str) -> &mut Self {
        self.actions.push((key.to_owned(), description.to_owned()));
        self
    }

    /// One of the tabs at the bottom.
    pub fn tab(&mut self, key: &str, label: &str, open: bool) -> &mut Self {
        self.tabs.push((key.to_owned(), label.to_owned(), open));
        self
    }

    /// Makes a small window of it that lies over something else.
    pub fn dialogue(&mut self) -> &mut Self {
        self.dialogue = true;
        self
    }

    /// Light letters on a dark ground.
    pub fn dark(&mut self) -> &mut Self {
        self.dark = true;
        self
    }

    /// A headline.
    pub fn heading(&mut self, text: &str) -> &mut Self {
        self.push(Block::Heading(text.to_owned()))
    }

    /// A text. The key is only its name.
    pub fn text(&mut self, key: &str, text: impl Into<String>) -> &mut Self {
        self.push(Block::Text { key: key.to_owned(), text: text.into() })
    }

    /// The button that matters most.
    pub fn button(&mut self, key: &str, label: &str) -> &mut Self {
        self.push(Block::Button { key: key.to_owned(), label: label.to_owned(), strong: true, enabled: true })
    }

    /// Another button.
    pub fn quiet_button(&mut self, key: &str, label: &str) -> &mut Self {
        self.push(Block::Button {
            key: key.to_owned(),
            label: label.to_owned(),
            strong: false,
            enabled: true,
        })
    }

    /// A button that is greyed out.
    pub fn dead_button(&mut self, key: &str, label: &str) -> &mut Self {
        self.push(Block::Button {
            key: key.to_owned(),
            label: label.to_owned(),
            strong: false,
            enabled: false,
        })
    }

    /// Several small buttons beside each other.
    pub fn buttons(&mut self, buttons: &[(&str, &str)]) -> &mut Self {
        let owned = buttons.iter().map(|(key, label)| ((*key).to_owned(), (*label).to_owned())).collect();
        self.push(Block::Buttons(owned))
    }

    /// A line of a list that can be tapped.
    pub fn row(&mut self, key: &str, title: &str, below: &str) -> &mut Self {
        self.push(Block::Row {
            key: key.to_owned(),
            title: title.to_owned(),
            below: below.to_owned(),
            switch: None,
        })
    }

    /// A line of a list with a switch in it.
    pub fn switch(&mut self, key: &str, title: &str, below: &str, on: bool) -> &mut Self {
        self.push(Block::Row {
            key: key.to_owned(),
            title: title.to_owned(),
            below: below.to_owned(),
            switch: Some(on),
        })
    }

    /// A field to write into.
    pub fn field(&mut self, key: &str, hint: &str, text: &str) -> &mut Self {
        self.push(Block::Field {
            key: key.to_owned(),
            hint: hint.to_owned(),
            text: text.to_owned(),
            secret: false,
        })
    }

    /// A field whose contents nobody may see.
    pub fn secret_field(&mut self, key: &str, hint: &str) -> &mut Self {
        self.push(Block::Field {
            key: key.to_owned(),
            hint: hint.to_owned(),
            text: String::new(),
            secret: true,
        })
    }

    /// A message in a conversation.
    pub fn bubble(&mut self, text: &str, mine: bool) -> &mut Self {
        self.push(Block::Bubble { text: text.to_owned(), mine })
    }

    /// Apps in rows of four.
    pub fn icons(&mut self, icons: Vec<(String, String, Colour)>) -> &mut Self {
        self.push(Block::Icons(icons))
    }

    /// An area of which the list only says that it is there.
    pub fn canvas(&mut self, key: &str, height: i32, spots: Vec<Spot>) -> &mut Self {
        self.push(Block::Canvas { key: key.to_owned(), height, spots })
    }

    /// Something that turns while the page is loading.
    pub fn progress(&mut self) -> &mut Self {
        self.push(Block::Progress)
    }

    /// The cursor is in this field, and the keyboard is open.
    pub fn focus(&mut self, key: Option<&str>) -> &mut Self {
        self.focus = key.map(ToOwned::to_owned);
        self
    }

    fn push(&mut self, block: Block) -> &mut Self {
        self.blocks.push(block);
        self
    }

    /// Lays the page out, scrolled by so many pixels.
    pub fn draw(&self, dress: Dress, scrolled: i32, generation: Generation) -> Drawn {
        Layout::new(self, dress, generation).draw(scrolled)
    }
}

/// The list and the picture of a page by itself, for whoever wants to show an app that the phone does not have. The
/// longer side of the picture is at most `longest`.
pub fn photograph(page: &Page, longest: u32) -> Option<(Screen, Picture)> {
    let generation = Generation::default();
    let drawn = page.draw(Dress::default(), 0, generation);
    let picture = paint(&drawn.strokes, &mut Letters::new(), SCREEN, generation, longest)?;
    Some((drawn.screen, picture))
}
