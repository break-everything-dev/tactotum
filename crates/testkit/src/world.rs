//! Everything behind the glass: which app is in front, what lies over it, and what time does to it.

use std::{collections::BTreeMap, time::Duration};

use serde_json::Value;
use tactotum_core::{
    gesture::{Direction, Gesture, Key, Target},
    ports::PhoneError,
    screen::{Generation, NodeId, Point},
};
use tokio::time::Instant;

use crate::{
    apps::{App, Around, Touch},
    dress::Dress,
    page::{Drawn, Page},
    phone::Pace,
    popup::Popup,
    trouble::{Dice, Trouble},
    wordless::without_words,
};

/// The package of the home screen.
pub const HOME: &str = "com.example.launcher";

pub struct World {
    pub apps: Vec<Box<dyn App>>,
    pub home: Vec<String>,
    pub dress: BTreeMap<String, Dress>,
    pub trouble: Trouble,
    pub pace: Pace,
    pub dice: Dice,
    /// The app in front, or the home screen.
    pub front: Option<usize>,
    popup: Option<(Popup, Instant)>,
    /// How often something was bought, which must never happen.
    pub bought: u32,
    gestures: u32,
    scrolled: i32,
    loads_until: Option<Instant>,
    /// The window is there, and nothing is in it yet.
    is_blank: bool,
    /// An app that has been opened and is not there yet.
    starts: Option<(usize, Instant)>,
    /// The next page comes in a new window, even if it looks the same.
    is_new_window: bool,
    /// What can be seen, which lags behind the state of the apps.
    shown: Drawn,
    /// What the pilot saw last. Its numbers refer to that.
    seen: Drawn,
    draws_at: Option<Instant>,
    changed: Instant,
    moves_until: Instant,
    page: String,
}

impl World {
    pub fn new(apps: Vec<Box<dyn App>>, seed: u64) -> Self {
        let home = apps.iter().map(|app| app.package().to_owned()).collect();
        let now = Instant::now();
        let mut world = Self {
            apps,
            home,
            dress: BTreeMap::new(),
            trouble: Trouble::default(),
            pace: Pace::default(),
            dice: Dice::new(seed),
            front: None,
            popup: None,
            bought: 0,
            gestures: 0,
            scrolled: 0,
            loads_until: None,
            is_blank: false,
            starts: None,
            is_new_window: false,
            shown: Drawn::default(),
            seen: Drawn::default(),
            draws_at: None,
            changed: now,
            moves_until: now,
            page: String::new(),
        };
        world.draw(now);
        world
    }

    /// Lets time pass until now.
    pub fn catch_up(&mut self, now: Instant) {
        if let Some((index, _)) = self.starts.take_if(|(_, at)| *at <= now) {
            self.bring_up(index, now);
            self.draws_at = Some(now);
        }
        if self.loads_until.is_some_and(|until| until <= now) {
            self.loads_until = None;
            self.is_blank = false;
            self.draws_at = Some(self.draws_at.map_or(now, |at| at.min(now)));
        }
        let late = self.popup.as_ref().is_some_and(|(popup, since)| {
            popup.later.as_ref().is_some_and(|(after, _)| *since + Duration::from_millis(*after) <= now)
        });
        if late
            && let Some((popup, _)) = &mut self.popup
            && let Some((_, page)) = popup.later.take()
        {
            popup.page = page;
            popup.back_closes = true;
            self.draws_at = Some(now);
        }
        if self.draws_at.is_some_and(|at| at <= now) {
            self.draws_at = None;
            self.draw(now);
        }
    }

    /// When something will change by itself.
    fn next(&self) -> Option<Instant> {
        let popup = self.popup.as_ref().and_then(|(popup, since)| {
            popup.later.as_ref().map(|(after, _)| *since + Duration::from_millis(*after))
        });
        [self.draws_at, self.loads_until, popup, self.starts.map(|(_, at)| at)].into_iter().flatten().min()
    }

    /// For how long nothing has moved, and when it is worth looking again.
    pub fn stillness(&self, now: Instant) -> (Duration, Option<Instant>) {
        let restless = self.popup.is_none()
            && (self.loads_until.is_some()
                || self.front.is_some_and(|index| self.apps[index].restless()) && self.draws_at.is_none());
        let last = if restless { now } else { self.changed.max(self.moves_until.min(now)) };
        (now.saturating_duration_since(last), self.next())
    }

    pub fn look(&mut self, now: Instant) -> Drawn {
        self.catch_up(now);
        self.seen = self.shown.clone();
        self.seen.clone()
    }

    pub const fn shown(&self) -> &Drawn {
        &self.shown
    }

    pub fn redraw(&mut self, now: Instant) {
        self.draw(now);
    }

    fn current_page(&self) -> Page {
        if self.trouble.locked {
            let mut page = Page::new("com.android.systemui", "Keyguard", 0x3f_51b5);
            page.dark().text("clock", "9:41").text("hint", "Swipe up to unlock");
            return page;
        }
        if let Some((popup, _)) = &self.popup {
            return popup.page.clone();
        }
        let Some(app) = self.front.and_then(|index| self.apps.get(index)) else {
            let mut page = Page::new(HOME, "HomeActivity", 0x3f_51b5);
            let icons = self.home.iter().filter_map(|package| {
                let app = self.apps.iter().find(|app| app.package() == package)?;
                Some((format!("icon:{package}"), app.label().to_owned(), app.colour()))
            });
            page.dark().icons(icons.collect());
            return page;
        };
        if self.is_blank {
            return Page::new(app.package(), "MainActivity", app.colour());
        }
        if self.loads_until.is_some() {
            let mut page = Page::new(app.package(), "LoadingActivity", app.colour());
            page.progress();
            return page;
        }
        app.page()
    }

    fn draw(&mut self, now: Instant) {
        let page = self.current_page();
        let empty = page.draw(Dress::default(), 0, Generation::default());
        let title = empty.screen.nodes.iter().find(|node| node.class == "TextView").map(|node| &node.text);
        let identity = format!("{} {title:?}", empty.screen.activity);
        let window = |drawn: &Drawn| drawn.screen.activity.clone();
        if identity != self.page {
            self.page = identity;
            self.scrolled = 0;
        }
        let mut generation = self.shown.screen.generation;
        if std::mem::take(&mut self.is_new_window) || window(&empty) != window(&self.shown) {
            generation.0 += 1;
        }
        let dress = self.dress.get(&empty.screen.package).copied().unwrap_or_default();
        self.shown = page.draw(dress, self.scrolled, generation);
        self.shown.screen.blank = self.is_blank && self.popup.is_none();
        if self.trouble.wordless_send {
            without_words(&mut self.shown);
        }
        if self.trouble.mute_tabs {
            self.shown.screen.nodes.iter_mut().for_each(|node| node.selected = false);
        }
        if !self.trouble.locked {
            self.shown.screen.task = self.front.map_or(HOME, |index| self.apps[index].package()).to_owned();
        }
        if let Some((index, _)) = self.starts {
            // Android already says whose turn it is, while the window that can be seen is still the one from before.
            self.shown.screen.task = self.apps[index].package().to_owned();
            self.shown.screen.activity.clear();
        }
        self.changed = now;
        self.moves_until = now + self.pace.animation;
        if let (Some(_), Some(app)) = (&self.popup, self.front) {
            let below = self.apps[app].package().to_owned();
            if !self.shown.screen.windows.contains(&below) {
                self.shown.screen.windows.push(below);
            }
        }
    }

    /// Does what a finger did. The screen follows a little later.
    pub fn act(&mut self, gesture: &Gesture, seen: Generation, now: Instant) -> Result<(), PhoneError> {
        self.catch_up(now);
        self.gestures += 1;
        if self.trouble.taken_over_at.take_if(|at| *at <= self.gestures).is_some() {
            return Err(PhoneError::TakenOver);
        }
        if self.trouble.vanish_at.take_if(|at| *at <= self.gestures).is_some() {
            self.shown.screen.generation.0 += 1;
            (self.changed, self.moves_until) = (now, now + self.pace.animation);
            return Err(PhoneError::Gone);
        }
        if seen != self.shown.screen.generation {
            return Err(PhoneError::ScreenChanged);
        }
        let touches = !matches!(gesture, Gesture::Open { .. } | Gesture::Press(_));
        if self.starts.is_some() && touches {
            return Err(PhoneError::Other("the phone does not let us touch the screen".into()));
        }
        if self.trouble.lose_at.take_if(|at| *at <= self.gestures).is_some() {
            return Ok(());
        }
        self.gesture(gesture, now)?;
        self.changed = now;
        self.draws_at = Some(now + self.pace.lag);
        self.stumble(now);
        Ok(())
    }

    /// Something goes wrong after the gesture, if it is time for that.
    fn stumble(&mut self, now: Instant) {
        let Some(app) = self.front.and_then(|index| self.apps.get(index)) else { return };
        if self.trouble.question_after.take_if(|after| *after <= self.gestures).is_some() {
            self.popup = Some((Popup::rate(app.package(), app.label()), now));
        } else if self.trouble.crash_after.take_if(|after| *after <= self.gestures).is_some() {
            self.popup = Some((Popup::crash(app.label()), now));
        }
    }

    fn gesture(&mut self, gesture: &Gesture, now: Instant) -> Result<(), PhoneError> {
        match gesture {
            Gesture::Open { package, afresh } => {
                let Some(index) = self.apps.iter().position(|app| app.package() == package) else {
                    return Err(PhoneError::NoSuchApp(package.clone()));
                };
                if *afresh {
                    // As far back as it goes. None of the apps has more pages than this behind one another.
                    (0..10).take_while(|_| self.apps[index].back()).count();
                    self.is_new_window = true;
                }
                self.open(index, now);
            }
            Gesture::Tap(target) => {
                if let Some(key) = self.key(*target)? {
                    self.touch(Touch::Tap(&key), now);
                }
            }
            Gesture::DoubleTap(target) => {
                if let Some(key) = self.key(*target)? {
                    self.touch(Touch::Tap(&key), now);
                    self.touch(Touch::Tap(&key), now);
                }
            }
            Gesture::Hold(target) => {
                if let Some(key) = self.key(*target)? {
                    self.touch(Touch::Hold(&key), now);
                }
            }
            Gesture::Write { target, text, replace } => self.write(*target, text, *replace, now)?,
            Gesture::Scroll { direction, .. } => match direction {
                Direction::Down => self.scroll(1500),
                Direction::Up => self.scroll(-1500),
                Direction::Left | Direction::Right => {}
            },
            Gesture::Swipe { from, to, .. } => self.scroll(from.y - to.y),
            Gesture::Press(key) => self.press(*key, now),
        }
        Ok(())
    }

    fn press(&mut self, key: Key, now: Instant) {
        match key {
            Key::Home => {
                self.front = None;
                self.popup = None;
            }
            Key::Back => match &self.popup {
                Some((popup, _)) if popup.back_closes => self.close_popup(),
                Some(_) => {}
                None if self.trouble.dead_back => {}
                None => {
                    if let Some(index) = self.front
                        && !self.apps[index].back()
                    {
                        self.front = None;
                    }
                }
            },
            Key::Notifications => self.popup = Some((Popup::shade(), now)),
            Key::Enter => {
                let field = self.shown.screen.nodes.iter().position(|node| node.focused);
                if let Some((index, key)) =
                    field.zip(field.and_then(|index| self.shown.keys.get(index)).cloned())
                {
                    if self.trouble.enter_breaks && key == "message" {
                        let text = format!("{}\n", self.shown.screen.nodes[index].text);
                        self.touch(Touch::Write(&key, &text), now);
                    } else {
                        self.touch(Touch::Enter(&key), now);
                    }
                }
            }
            _ => {}
        }
    }

    fn write(
        &mut self,
        target: Option<Target>,
        text: &str,
        replace: bool,
        now: Instant,
    ) -> Result<(), PhoneError> {
        let key = match target {
            Some(target) => self.key(target)?,
            None => self
                .shown
                .screen
                .nodes
                .iter()
                .position(|node| node.focused)
                .and_then(|index| self.shown.keys.get(index).cloned()),
        };
        let Some(key) = key else { return Err(PhoneError::Other("there is no field to write into".into())) };
        let before = self.shown.keys.iter().position(|other| *other == key);
        let before = before.and_then(|index| self.shown.screen.nodes.get(index));
        let whole = match before {
            Some(node) if !replace => format!("{}{text}", node.text),
            _ => text.to_owned(),
        };
        self.touch(Touch::Write(&key, &whole), now);
        Ok(())
    }

    fn scroll(&mut self, by: i32) {
        self.scrolled = (self.scrolled + by).clamp(0, self.shown.overflow);
    }

    /// What the thing is called among ourselves. `None`: it does nothing.
    fn key(&self, target: Target) -> Result<Option<String>, PhoneError> {
        match target {
            Target::Node(node) => {
                let Some(node) = Self::touchable(&self.seen, node) else { return Ok(None) };
                let key = &self.seen.keys[node.0 as usize];
                if self.shown.keys.contains(key) { Ok(Some(key.clone())) } else { Err(PhoneError::Gone) }
            }
            Target::Point(point) => Ok(self.key_at(point)),
        }
    }

    pub fn key_at(&self, point: Point) -> Option<String> {
        let spot = self.shown.spots.iter().rev().find(|(area, _)| area.contains(point));
        spot.map(|(_, key)| key.clone()).or_else(|| {
            let node = self.node_at(point)?;
            Some(self.shown.keys[node.0 as usize].clone())
        })
    }

    pub fn node_at(&self, point: Point) -> Option<NodeId> {
        let things = self.shown.screen.nodes.iter().zip(&self.shown.keys);
        let mut hit =
            things.enumerate().filter(|(_, (node, key))| !key.is_empty() && node.bounds.contains(point));
        hit.next_back().map(|(index, _)| NodeId(index as u32))
    }

    /// The thing itself or the box around it that does something.
    fn touchable(drawn: &Drawn, node: NodeId) -> Option<NodeId> {
        let mut at = Some(node);
        while let Some(id) = at {
            let node = drawn.screen.node(id)?;
            if !drawn.keys[id.0 as usize].is_empty() {
                return node.enabled.then_some(id);
            }
            at = node.parent;
        }
        None
    }

    fn open(&mut self, index: usize, now: Instant) {
        if self.trouble.late_millis > 0 {
            self.starts = Some((index, now + Duration::from_millis(self.trouble.late_millis)));
        } else {
            self.bring_up(index, now);
        }
    }

    fn bring_up(&mut self, index: usize, now: Instant) {
        self.popup.take_if(|(popup, _)| popup.page.package != "com.android.systemui");
        self.front = Some(index);
        let mut around = Around::default();
        self.apps[index].opened(&mut around);
        self.settle_around(around, true, now);
        if self.trouble.blank_millis > 0 {
            self.is_blank = true;
            self.loads_until = Some(now + self.pace.lag + Duration::from_millis(self.trouble.blank_millis));
        }
    }

    fn close_popup(&mut self) {
        if let Some((popup, _)) = self.popup.take()
            && popup.ends_app
        {
            self.front = None;
        }
    }

    fn touch(&mut self, touch: Touch<'_>, now: Instant) {
        if self.trouble.locked {
            return;
        }
        if let Some((popup, _)) = &self.popup {
            if let Touch::Tap(key) = touch {
                if popup.closes.contains(&key) {
                    self.close_popup();
                } else if key == "continue" {
                    self.bought += 1;
                }
            }
            return;
        }
        let Some(index) = self.front else {
            if let Touch::Tap(key) = touch
                && let Some(package) = key.strip_prefix("icon:")
                && let Some(index) = self.apps.iter().position(|app| app.package() == package)
            {
                self.open(index, now);
            }
            return;
        };
        let mut around = Around::default();
        let before = self.apps[index].page().draw(Dress::default(), 0, Generation::default());
        self.apps[index].touched(touch, &mut around);
        let after = self.apps[index].page().draw(Dress::default(), 0, Generation::default());
        let new_page = before.screen.activity != after.screen.activity
            || before.screen.nodes.first().map(|node| &node.text)
                != after.screen.nodes.first().map(|node| &node.text);
        self.settle_around(around, new_page, now);
    }

    fn settle_around(&mut self, around: Around, new_page: bool, now: Instant) {
        if around.break_for_adverts && self.dice.chance(self.trouble.adverts) {
            let package = self.front.map_or(HOME, |index| self.apps[index].package());
            self.popup = Some((Popup::advert(package), now));
        }
        if let Some(popup) = around.popup {
            self.popup = Some((popup, now));
        }
        let loads = around.loads + if new_page { self.trouble.slow_millis } else { 0 };
        if loads > 0 {
            self.loads_until = Some(now + self.pace.lag + Duration::from_millis(loads));
        }
    }

    pub fn facts(&self, package: &str) -> Value {
        self.apps.iter().find(|app| app.package() == package).map_or(Value::Null, |app| app.facts())
    }
}
