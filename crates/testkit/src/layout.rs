//! Puts the blocks of a page into their places.

use tactotum_core::screen::{Generation, Node, NodeId, Rect, Screen};

use crate::{
    dress::Dress,
    page::{Block, Drawn, Page, SCREEN},
    paint::{Colour, Stroke},
};

const STATUS: i32 = 90;
const BAR: i32 = 160;
const TABS: i32 = 170;
const KEYBOARD: i32 = 860;
const MARGIN: i32 = 48;
const INK: Colour = 0x1f_2430;
const FAINT: Colour = 0x6b_7280;
const PAPER: Colour = 0xf6_f5fb;
const CARD: Colour = 0xff_ffff;

/// Puts everything into its place.
pub struct Layout<'a> {
    page: &'a Page,
    dress: Dress,
    drawn: Drawn,
    /// Nothing outside can be seen.
    visible: Rect,
}

/// What a thing is, apart from where it is.
#[derive(Default)]
struct Thing<'a> {
    class: &'a str,
    key: &'a str,
    text: &'a str,
    description: &'a str,
    hint: &'a str,
}

const fn rect(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
    Rect { left, top, right, bottom }
}

impl<'a> Layout<'a> {
    pub fn new(page: &'a Page, dress: Dress, generation: Generation) -> Self {
        let screen = Screen {
            generation,
            look: 0,
            package: page.package.clone(),
            activity: page.activity.clone(),
            task: String::new(),
            windows: vec![page.package.clone()],
            size: SCREEN,
            keyboard: page.focus.is_some(),
            secret: false,
            blank: false,
            nodes: Vec::new(),
        };
        let visible = rect(0, 0, SCREEN.width, SCREEN.height);
        Self { page, dress, drawn: Drawn { screen, ..Drawn::default() }, visible }
    }

    pub fn draw(mut self, scrolled: i32) -> Drawn {
        let whole = rect(0, 0, SCREEN.width, SCREEN.height);
        let root = self.add(None, whole, &Thing { class: "FrameLayout", ..Thing::default() });
        let ground = if self.page.dark { 0x14_1622 } else { PAPER };
        self.fill(whole, 0, ground);
        if self.page.dialogue {
            self.fill(whole, 0, 0x5c_5f6b);
            let height = self.page.blocks.iter().map(Self::height).sum::<i32>() + 2 * MARGIN;
            let top = (SCREEN.height - height) / 2;
            let area = rect(90, top, SCREEN.width - 90, top + height);
            self.fill(area, 56, CARD);
            let sheet = self.add(root, area, &Thing { class: "LinearLayout", ..Thing::default() });
            self.blocks(sheet, area, MARGIN);
            return self.drawn;
        }
        let mut top = STATUS;
        let barred = self.page.title.is_some() || !self.page.actions.is_empty();
        self.fill(rect(0, 0, SCREEN.width, if barred { STATUS + BAR } else { STATUS }), 0, ground);
        self.status();
        if barred {
            self.bar(root, rect(0, top, SCREEN.width, top + BAR));
            top += BAR;
        }
        let mut bottom = SCREEN.height;
        if self.page.focus.is_some() {
            bottom -= KEYBOARD;
            self.fill(rect(0, bottom, SCREEN.width, SCREEN.height), 0, 0xd5_d8e2);
            self.write(rect(0, bottom, SCREEN.width, SCREEN.height), "q w e r t y u i o p", 56, FAINT, true);
        } else if !self.page.tabs.is_empty() {
            bottom -= TABS;
            self.tabs(root, rect(0, bottom, SCREEN.width, SCREEN.height));
        }
        let area = rect(0, top, SCREEN.width, bottom);
        let content: i32 = self.page.blocks.iter().map(Self::height).sum();
        self.drawn.overflow = (content - (bottom - top)).max(0);
        let scrolled = scrolled.clamp(0, self.drawn.overflow);
        let list = Thing { class: "RecyclerView", key: "list", ..Thing::default() };
        let list = self.add(root, area, &list);
        if let Some(node) = self.drawn.screen.nodes.last_mut() {
            node.scrollable = self.drawn.overflow > 0;
        }
        // What scrolls is painted first, so that the bars lie over it.
        let bars = self.drawn.strokes.split_off(1);
        self.visible = area;
        self.blocks(list, rect(0, top - scrolled, SCREEN.width, bottom), 0);
        self.drawn.strokes.extend(bars);
        self.drawn
    }

    fn status(&mut self) {
        let ink = if self.page.dark { 0xe5_e7f0 } else { INK };
        self.write(rect(60, 0, 400, STATUS), "9:41", 40, ink, false);
        self.fill(rect(960, 34, 1020, 60), 8, ink);
    }

    fn bar(&mut self, root: Option<NodeId>, area: Rect) {
        let bar = self.add(root, area, &Thing { class: "ViewGroup", key: "toolbar", ..Thing::default() });
        let mut left = MARGIN;
        let ink = if self.page.dark { 0xf5_f5ff } else { INK };
        if let Some((title, back)) = self.page.title.clone() {
            if back {
                let arrow = rect(20, area.top + 20, 140, area.bottom - 20);
                let thing = Thing {
                    class: "ImageButton",
                    key: "back",
                    description: "Navigate up",
                    ..Thing::default()
                };
                self.touchable(bar, arrow, &thing);
                self.write(arrow, "<", 60, ink, true);
                left = 160;
            }
            let place = rect(left, area.top, 760, area.bottom);
            let thing = Thing { class: "TextView", text: &title, ..Thing::default() };
            self.add(bar, place, &thing);
            self.write(place, &title, 56, ink, false);
        }
        let mut right = SCREEN.width - 20;
        for (key, description) in &self.page.actions {
            let place = rect(right - 120, area.top + 20, right, area.bottom - 20);
            self.touchable(bar, place, &Thing { class: "ImageView", key, description, ..Thing::default() });
            let accent = self.page.accent;
            self.drawn.strokes.push(Stroke::Disc { area: inset(place, 14), colour: accent });
            let initial: String = self.dress.say(description).chars().take(1).collect();
            self.write(place, &initial, 44, CARD, true);
            right -= 130;
        }
    }

    fn tabs(&mut self, root: Option<NodeId>, area: Rect) {
        self.fill(area, 0, if self.page.dark { 0x1f_2233 } else { CARD });
        let bar = self.add(root, area, &Thing { class: "BottomNavigationView", ..Thing::default() });
        let mut tabs = self.page.tabs.clone();
        if self.dress.moved() {
            tabs.reverse();
        }
        let width = SCREEN.width / whole(tabs.len().max(1));
        for (index, (key, label, open)) in tabs.iter().enumerate() {
            let left = width * whole(index);
            let place = rect(left, area.top, left + width, area.bottom);
            let tab = self.touchable(bar, place, &Thing { class: "FrameLayout", key, ..Thing::default() });
            if let Some(node) = self.drawn.screen.nodes.last_mut() {
                node.selected = *open;
            }
            let colour = if *open { self.page.accent } else { FAINT };
            self.add(tab, place, &Thing { class: "TextView", text: label, ..Thing::default() });
            self.write(place, label, 40, colour, true);
        }
    }

    fn height(block: &Block) -> i32 {
        match block {
            Block::Heading(_) => 130,
            Block::Text { text, .. } => 40 + 62 * (whole(text.chars().count()) / 40 + 1),
            Block::Button { .. } | Block::Buttons(_) => 170,
            Block::Row { .. } => 190,
            Block::Field { .. } => 180,
            Block::Bubble { text, .. } => 70 + 62 * (whole(text.chars().count()) / 30 + 1),
            Block::Icons(icons) => 330 * whole(icons.len().div_ceil(4)),
            Block::Canvas { height, .. } => *height,
            Block::Progress => 600,
        }
    }

    fn blocks(&mut self, parent: Option<NodeId>, area: Rect, inset: i32) {
        let mut blocks: Vec<&Block> = self.page.blocks.iter().collect();
        if self.dress.moved() && !self.page.dialogue {
            blocks.reverse();
        }
        let mut top = area.top + inset;
        for block in blocks {
            let height = Self::height(block);
            self.block(parent, block, rect(area.left + inset / 2, top, area.right - inset / 2, top + height));
            top += height;
        }
    }

    fn block(&mut self, parent: Option<NodeId>, block: &Block, area: Rect) {
        let inner = rect(area.left + MARGIN, area.top + 16, area.right - MARGIN, area.bottom - 16);
        let ink = if self.page.dark { 0xf0_f1fa } else { INK };
        match block {
            Block::Heading(text) => {
                self.add(parent, inner, &Thing { class: "TextView", text, ..Thing::default() });
                self.write(inner, text, 60, ink, false);
            }
            Block::Text { key, text } => {
                self.label(parent, inner, key, text);
                self.write(inner, text, 44, ink, false);
            }
            Block::Button { key, label, strong, enabled } => {
                self.touchable(
                    parent,
                    inner,
                    &Thing { class: "Button", key, text: label, ..Thing::default() },
                );
                if let Some(node) = self.drawn.screen.nodes.last_mut() {
                    node.enabled = *enabled;
                }
                let (ground, letters) = match (strong, enabled) {
                    (_, false) => (0xe3_e4ea, 0xa0_a4b0),
                    (true, true) => (self.page.accent, CARD),
                    (false, true) => (0xe6_e6f2, INK),
                };
                self.fill(inner, 60, ground);
                self.write(inner, label, 48, letters, true);
            }
            Block::Buttons(buttons) => self.small_buttons(parent, inner, buttons),
            Block::Row { key, title, below, switch } => {
                self.row(parent, inner, (key, title, below), *switch);
            }
            Block::Field { key, hint, text, secret } => self.field(parent, inner, (key, hint, text), *secret),
            Block::Bubble { text, mine } => {
                let place = if *mine {
                    rect(inner.left + 260, inner.top, inner.right, inner.bottom)
                } else {
                    rect(inner.left, inner.top, inner.right - 260, inner.bottom)
                };
                let (ground, letters) = if *mine { (self.page.accent, CARD) } else { (CARD, INK) };
                self.fill(place, 40, ground);
                self.add(
                    parent,
                    place,
                    &Thing { class: "TextView", key: "bubble", text, ..Thing::default() },
                );
                self.write(
                    rect(place.left + 30, place.top, place.right - 30, place.bottom),
                    text,
                    42,
                    letters,
                    false,
                );
            }
            Block::Icons(icons) => self.icons(parent, inner, icons),
            Block::Canvas { key, spots, .. } => {
                self.add(parent, area, &Thing { class: "View", key, ..Thing::default() });
                self.fill(area, 0, 0xdc_efdf);
                for spot in spots {
                    let place = rect(
                        area.left + spot.area.left,
                        area.top + spot.area.top,
                        area.left + spot.area.right,
                        area.top + spot.area.bottom,
                    );
                    self.fill(place, 36, spot.colour);
                    self.write(place, &spot.label, 50, CARD, true);
                    if !spot.key.is_empty() {
                        self.drawn.spots.push((place, spot.key.clone()));
                    }
                }
            }
            Block::Progress => {
                let place = rect(area.left + 440, area.top + 200, area.right - 440, area.top + 400);
                self.add(parent, place, &Thing { class: "ProgressBar", ..Thing::default() });
                self.drawn.strokes.push(Stroke::Disc { area: place, colour: self.page.accent });
            }
        }
    }

    fn small_buttons(&mut self, parent: Option<NodeId>, inner: Rect, buttons: &[(String, String)]) {
        let mut buttons = buttons.to_vec();
        if self.dress.moved() {
            buttons.reverse();
        }
        let width = (inner.right - inner.left) / whole(buttons.len().max(1));
        for (index, (key, label)) in buttons.iter().enumerate() {
            let left = inner.left + width * whole(index);
            let place = rect(left + 8, inner.top, left + width - 8, inner.bottom);
            self.touchable(parent, place, &Thing { class: "Button", key, text: label, ..Thing::default() });
            self.fill(place, 60, 0xe6_e6f2);
            self.write(place, label, 44, INK, true);
        }
    }

    fn row(
        &mut self,
        parent: Option<NodeId>,
        inner: Rect,
        (key, title, below): (&str, &str, &str),
        switch: Option<bool>,
    ) {
        self.fill(inner, 36, if self.page.dark { 0x24_2840 } else { CARD });
        let ink = if self.page.dark { 0xf0_f1fa } else { INK };
        let row = if switch.is_some() {
            self.add(parent, inner, &Thing { class: "ViewGroup", ..Thing::default() })
        } else {
            self.touchable(parent, inner, &Thing { class: "ViewGroup", key, ..Thing::default() })
        };
        let middle = if below.is_empty() { inner.bottom } else { inner.top + 90 };
        let right = if switch.is_some() { inner.right - 220 } else { inner.right - 30 };
        let place = rect(inner.left + 30, inner.top, right, middle);
        self.label(row, place, "title", title);
        self.write(place, title, 48, ink, false);
        if !below.is_empty() {
            let place = rect(inner.left + 30, middle, right, inner.bottom);
            self.label(row, place, "summary", below);
            self.write(place, below, 38, FAINT, false);
        }
        if let Some(on) = switch {
            let place = rect(inner.right - 190, inner.top + 40, inner.right - 30, inner.bottom - 40);
            self.touchable(row, place, &Thing { class: "Switch", key, ..Thing::default() });
            if let Some(node) = self.drawn.screen.nodes.last_mut() {
                (node.checkable, node.checked) = (true, on);
            }
            self.fill(place, 60, if on { self.page.accent } else { 0xc4_c7d2 });
            let side = place.bottom - place.top - 12;
            let left = if on { place.right - 6 - side } else { place.left + 6 };
            let knob = rect(left, place.top + 6, left + side, place.bottom - 6);
            self.drawn.strokes.push(Stroke::Disc { area: knob, colour: CARD });
        }
    }

    fn field(
        &mut self,
        parent: Option<NodeId>,
        inner: Rect,
        (key, hint, text): (&str, &str, &str),
        secret: bool,
    ) {
        self.touchable(parent, inner, &Thing { class: "EditText", key, text, hint, ..Thing::default() });
        let focused = self.page.focus.as_deref() == Some(key);
        if let Some(node) = self.drawn.screen.nodes.last_mut() {
            (node.editable, node.focused, node.password) = (true, focused, secret);
        }
        self.fill(inner, 40, if focused { 0xe4_e9ff } else { 0xec_ecf4 });
        let place = rect(inner.left + 40, inner.top, inner.right - 40, inner.bottom);
        if text.is_empty() {
            self.write(place, hint, 46, FAINT, false);
        } else {
            self.write(place, text, 46, INK, false);
        }
    }

    fn icons(&mut self, parent: Option<NodeId>, inner: Rect, icons: &[(String, String, Colour)]) {
        let width = (inner.right - inner.left) / 4;
        for (index, (key, label, colour)) in icons.iter().enumerate() {
            let (column, line) = (whole(index % 4), whole(index / 4));
            let (left, top) = (inner.left + column * width, inner.top + line * 330);
            let place = rect(left, top, left + width, top + 310);
            let thing = Thing { class: "TextView", key, text: label, description: label, ..Thing::default() };
            self.touchable(parent, place, &thing);
            if let Some(node) = self.drawn.screen.nodes.last_mut() {
                node.long_clickable = true;
            }
            let picture = rect(left + 32, top + 20, left + width - 32, top + 20 + width - 64);
            self.fill(picture, 56, *colour);
            let initial: String = label.chars().take(1).collect();
            self.write(picture, &initial, 90, CARD, true);
            let ink = if self.page.dark { 0xf0_f1fa } else { INK };
            self.write(rect(left, picture.bottom, left + width, picture.bottom + 90), label, 36, ink, true);
        }
    }

    fn label(&mut self, parent: Option<NodeId>, area: Rect, key: &str, text: &str) {
        self.add(parent, area, &Thing { class: "TextView", key, text, ..Thing::default() });
    }

    fn touchable(&mut self, parent: Option<NodeId>, area: Rect, thing: &Thing<'_>) -> Option<NodeId> {
        let node = self.add(parent, area, thing);
        if node.is_some() {
            if let Some(node) = self.drawn.screen.nodes.last_mut() {
                node.clickable = true;
            }
            if let Some(key) = self.drawn.keys.last_mut() {
                thing.key.clone_into(key);
            }
        }
        node
    }

    /// Adds a node, unless nothing can be seen of it.
    fn add(&mut self, parent: Option<NodeId>, area: Rect, thing: &Thing<'_>) -> Option<NodeId> {
        let bounds = rect(
            area.left.max(self.visible.left),
            area.top.max(self.visible.top),
            area.right.min(self.visible.right),
            area.bottom.min(self.visible.bottom),
        );
        if bounds.is_empty() {
            return None;
        }
        let name = thing.key.split(':').next().unwrap_or_default();
        self.drawn.screen.nodes.push(Node {
            parent,
            class: thing.class.to_owned(),
            name: self.dress.name(&self.page.package, name),
            text: self.dress.say(thing.text),
            description: self.dress.say(thing.description),
            hint: self.dress.say(thing.hint),
            bounds,
            enabled: true,
            ..Node::default()
        });
        self.drawn.keys.push(String::new());
        Some(NodeId(self.drawn.screen.nodes.len() as u32 - 1))
    }

    fn fill(&mut self, area: Rect, round: i32, colour: Colour) {
        if area.bottom > self.visible.top && area.top < self.visible.bottom {
            self.drawn.strokes.push(Stroke::Fill { area, round, colour });
        }
    }

    fn write(&mut self, area: Rect, text: &str, size: i32, colour: Colour, centred: bool) {
        if area.bottom > self.visible.top && area.top < self.visible.bottom {
            self.drawn.strokes.push(Stroke::Text { area, text: self.dress.say(text), size, colour, centred });
        }
    }
}

/// A number of things as a number of pixels.
fn whole(count: usize) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}

const fn inset(area: Rect, by: i32) -> Rect {
    rect(area.left + by, area.top + by, area.right - by, area.bottom - by)
}
