//! What was really done in a run, with what the screen looked like before and after. Routes are made of it.

use tactotum_core::{
    route::{RouteDeed, find, landmarks},
    screen::{Screen, tree::Tree},
    words::quoted,
};

use crate::{
    view::{data, title},
    walk::target,
};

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

    /// How a switch stands that was touched, if it stands differently now.
    pub fn new_state(&self) -> Option<bool> {
        let looks = target(&self.what)?;
        let tree = Tree::new(self.after.as_ref()?);
        let now = tree.node(find(&tree, looks)?.node).filter(|node| node.checkable)?.checked;
        (looks.checked == Some(!now)).then_some(now)
    }

    /// What came of it, in a few words for a model: small ones do not see by themselves that they get on.
    pub fn effect(&self) -> Option<String> {
        let after = self.after.as_ref()?;
        if let Some(on) = self.new_state() {
            return Some(format!("it is {} now", if on { "ON" } else { "OFF" }));
        }
        if self.was_in_vain() {
            return Some("nothing changed".into());
        }
        if let RouteDeed::Write { text, .. } = &self.what
            && after.nodes.iter().any(|node| node.editable && node.text.trim() == text.trim())
        {
            return Some("it is in the field now".into());
        }
        let page = title(after).filter(|page| title(&self.before) != Some(page));
        if let Some(page) = page {
            return Some(format!("now on the page {}", quoted(&data(page, 40))));
        }
        let news = landmarks::news(Some(&self.before), &Tree::new(after));
        let news: Vec<String> = news
            .iter()
            .filter(|landmark| !landmark.text.is_empty())
            .take(2)
            .map(|landmark| quoted(&data(&landmark.text, 40)))
            .collect();
        (!news.is_empty()).then(|| format!("new on the screen: {}", news.join(", ")))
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

/// A deed as a model is told of it. What is on a button comes from the phone, and must not look like a part of ours.
pub fn told(deed: &RouteDeed) -> String {
    data(&deed.in_words(), 300)
}
