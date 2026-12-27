//! What was really done in a run, with what the screen looked like before and after. Routes are made of it.

use tactotum_core::{
    route::{RouteDeed, find, landmarks},
    screen::{Screen, tree::Tree},
};

use crate::{view::data, walk::target};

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
    /// An app was opened at its first page, wherever it had been left.
    pub afresh: bool,
    /// By this something went out to other people.
    pub sends: bool,
    /// Something was to go out by this, and it can still be read in its field.
    pub stuck: bool,
}

impl Deed {
    /// It was done to something that only a picture shows, so the list cannot tell what came of it.
    pub fn was_painted(&self) -> bool {
        target(&self.what).is_some_and(|looks| !looks.seen_as.is_empty())
    }

    /// How a switch stands that was touched, if it stands differently now.
    pub fn new_state(&self) -> Option<bool> {
        let looks = target(&self.what)?;
        let tree = Tree::new(self.after.as_ref()?);
        let now = tree.node(find(&tree, looks)?.node).filter(|node| node.checkable)?.checked;
        (looks.checked == Some(!now)).then_some(now)
    }

    /// Nobody has seen yet what comes of it, and now the screen still looks as it did.
    pub fn is_pending(&self, now: &Screen) -> bool {
        self.after.is_none() && landmarks::fingerprint(now) == landmarks::fingerprint(&self.before)
    }

    /// The list says the same as before. If a picture was touched, that means nothing.
    pub fn looks_the_same(&self) -> bool {
        let same = |after: &Screen| landmarks::fingerprint(after) == landmarks::fingerprint(&self.before);
        self.after.as_ref().is_some_and(same)
    }

    /// Nothing on the screen has changed.
    pub fn was_in_vain(&self) -> bool {
        !self.was_painted() && self.looks_the_same()
    }
}

/// A deed as a model is told of it. What is on a button comes from the phone, and must not look like a part of ours.
pub fn told(deed: &RouteDeed) -> String {
    data(&deed.in_words(), 300)
}
