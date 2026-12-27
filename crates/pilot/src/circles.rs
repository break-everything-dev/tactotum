//! Notices that a run goes round in circles.

use std::collections::BTreeMap;

/// What was tried where, and how often.
#[derive(Debug, Default)]
pub struct Circles {
    /// The same thing on the same screen.
    tried: BTreeMap<(u64, String), u32>,
    /// How often the same screen was looked at before deciding.
    seen: BTreeMap<u64, u32>,
    /// Steps in a row that have changed nothing.
    in_vain: u32,
    /// How often help was called.
    pub helped: u32,
}

/// How things are going.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    /// Well enough.
    Fine,
    /// It is time to try something else, or to ask somebody cleverer.
    Stuck,
    /// Nothing has helped.
    Hopeless,
}

impl Circles {
    /// Something is about to be done on this screen. Says how often it has been done there before.
    pub fn trying(&mut self, screen: u64, what: &str) -> u32 {
        let times = self.tried.entry((screen, what.to_owned())).or_default();
        *times += 1;
        *times - 1
    }

    /// A step is over, and it has or has not changed anything.
    pub fn stepped(&mut self, changed: bool) {
        self.in_vain = if changed { 0 } else { self.in_vain + 1 };
    }

    /// A decision is about to be made on this screen.
    pub fn deciding(&mut self, screen: u64) -> Progress {
        let times = self.seen.entry(screen).or_default();
        *times += 1;
        let stuck = *times >= 4 || self.in_vain >= 3;
        if !stuck {
            return Progress::Fine;
        }
        // Whoever helps gets a fresh start.
        self.seen.clear();
        self.in_vain = 0;
        self.helped += 1;
        if self.helped >= 3 { Progress::Hopeless } else { Progress::Stuck }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_screen_again_and_again_is_a_circle() {
        let mut circles = Circles::default();
        let progress: Vec<Progress> =
            [1, 2, 1, 2, 1, 2, 1].iter().map(|screen| circles.deciding(*screen)).collect();
        assert_eq!(progress[..6], [Progress::Fine; 6]);
        assert_eq!(progress[6], Progress::Stuck);
    }

    #[test]
    fn three_steps_that_change_nothing_are_enough() {
        let mut circles = Circles::default();
        for screen in 0..3 {
            assert_eq!(circles.deciding(screen), Progress::Fine);
            circles.stepped(false);
        }
        assert_eq!(circles.deciding(9), Progress::Stuck);
        assert_eq!(circles.deciding(10), Progress::Fine, "help gets a chance");
    }

    #[test]
    fn help_is_not_called_for_ever() {
        let mut circles = Circles::default();
        let last =
            std::iter::repeat_with(|| circles.deciding(1)).find(|progress| *progress == Progress::Hopeless);
        assert_eq!(last, Some(Progress::Hopeless));
    }

    #[test]
    fn what_was_tried_before_is_known() {
        let mut circles = Circles::default();
        assert_eq!(circles.trying(1, "Tap “Play”"), 0);
        assert_eq!(circles.trying(1, "Tap “Play”"), 1);
        assert_eq!(circles.trying(2, "Tap “Play”"), 0);
    }
}
