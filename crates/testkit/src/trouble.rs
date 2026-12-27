//! What goes wrong on purpose.

/// Everything that can go wrong. Each trouble that counts gestures happens once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Trouble {
    /// After so many gestures, "Do you like it?" lies over the app.
    pub question_after: Option<u32>,
    /// After so many gestures, the app crashes.
    pub crash_after: Option<u32>,
    /// At this gesture, what was to be touched is gone and the screen has been built anew.
    pub vanish_at: Option<u32>,
    /// This gesture gets lost: the app is busy and does not notice it.
    pub lose_at: Option<u32>,
    /// At this gesture, somebody touches the glass.
    pub taken_over_at: Option<u32>,
    /// Every new page takes so many milliseconds to load.
    pub slow_millis: u64,
    /// When an app is opened, nothing at all happens for so many milliseconds.
    pub late_millis: u64,
    /// When an app is opened, its window is there so many milliseconds before anything is in it.
    pub blank_millis: u64,
    /// In a hundred breaks of the game, so many are filled with an advertisement.
    pub adverts: u32,
    /// Tabs do not say which of them is open. It can only be seen by its colour.
    pub mute_tabs: bool,
    /// Messengers send by a picture beside the field that says nothing about itself. Before anything is written, there is
    /// the picture of somebody at its place.
    pub wordless_send: bool,
    /// The enter key begins a new line in every field.
    pub enter_breaks: bool,
    /// The key "back" does nothing, as in many games.
    pub dead_back: bool,
    /// The lock screen is in front.
    pub locked: bool,
}

/// Numbers that look random and are the same for the same seed.
#[derive(Debug, Clone)]
pub struct Dice(u64);

impl Dice {
    /// The same seed throws the same numbers.
    pub const fn new(seed: u64) -> Self {
        Self(seed ^ 0x9E37_79B9_7F4A_7C15)
    }

    /// The next number.
    pub const fn throw(&mut self) -> u64 {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 16
    }

    /// Happens in so many of a hundred cases.
    pub const fn chance(&mut self, percent: u32) -> bool {
        self.throw() % 100 < percent as u64
    }
}
