//! What was really done in a run, with what the screen looked like before and after. Routes are made of it.

use tactotum_core::{
    route::{RouteDeed, landmarks},
    screen::Screen,
};

use crate::walk::target;

/// One thing that was done.
#[derive(Debug, Clone)]
pub struct Deed {
    /// What.
    pub what: RouteDeed,
    /// The screen on which it was done.
    pub before: Screen,
    /// What came of it. `None` as long as nobody has looked.
    pub after: Option<Screen>,
    /// The step of the known route that this was.
    pub known: Option<usize>,
    /// The step of the known route in whose place this was done.
    pub instead_of: Option<usize>,
    /// It was only done to get out of the way of something, or to get back on track. Not worth learning.
    pub aside: bool,
}

impl Deed {
    /// It was done to something that only a picture shows, so the list cannot tell what came of it.
    pub fn was_painted(&self) -> bool {
        target(&self.what).is_some_and(|looks| !looks.seen_as.is_empty())
    }

    /// Nothing on the screen has changed.
    pub fn was_in_vain(&self) -> bool {
        if self.was_painted() {
            return false;
        }
        let same = |after: &Screen| landmarks::fingerprint(after) == landmarks::fingerprint(&self.before);
        self.after.as_ref().is_some_and(same)
    }
}
