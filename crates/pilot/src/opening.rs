//! Opening an app. Android brings it back as it was left, which may be in the middle of something, or on a page that it
//! has borrowed from another app.

use std::time::Duration;

use tactotum_core::{
    gesture::{Gesture, Key},
    route::{RouteDeed, landmarks},
    run::Outcome,
    screen::Screen,
    text::plain,
};

use crate::{
    flight::{Flight, Going},
    hands::{Act, Did, STARTING},
    reach::STILL,
    trace::Deed,
    walk::route_act,
};

impl Flight<'_> {
    /// How to open an app from here: as it was left, or afresh.
    ///
    /// Afresh is the way to a page that everybody knows, but it may cost its owner something that was begun there. So it
    /// is only done where nobody was using the phone, or where this run has been in the app already and whoever wants to
    /// open it once more has got lost in it. What was written in this run and is still in its field is never given up.
    pub fn opening(&self, package: &str, screen: &Screen) -> Gesture {
        let has_entered = self.trace.iter().any(|deed| led_into(deed, package));
        let has_been_there = has_entered || self.trace.iter().any(|deed| deed.before.is_of(package));
        let is_first = self.job.unattended && !has_been_there;
        let is_lost = has_entered && screen.is_of(package);
        let afresh = (is_first || is_lost) && !self.is_unsent(screen);
        Gesture::Open { package: package.to_owned(), afresh }
    }

    /// Closes the notices if they lie over everything, since an app that is opened may come up beneath them.
    pub async fn without_shade(&mut self, screen: Screen) -> Going<Screen> {
        if !screen.is_shade() {
            return Ok(screen);
        }
        let act =
            Act { aside: true, ..route_act(Gesture::Press(Key::Home), RouteDeed::Press(Key::Home), None) };
        self.act(&screen, act).await?;
        self.arrive().await
    }

    /// The app has shown its first page in this run, so what is not there will not be found by going back.
    pub fn began_afresh(&self, package: &str) -> bool {
        self.trace.iter().rev().find(|deed| opens(deed, package)).is_some_and(|deed| deed.afresh)
    }

    /// An app has been opened, and what was in front before still is. Starting one is quiet for a while before its window
    /// comes. If something else comes instead, such as a question about permissions, there is nothing more to wait for.
    fn is_opening(&self, screen: &Screen) -> bool {
        self.trace.last().filter(|deed| deed.after.is_none()).is_some_and(|deed| {
            matches!(&deed.what, RouteDeed::Open { package: wanted, .. } if !screen.is_of(wanted))
                && deed.before.package == screen.package
        })
    }

    /// An app is still coming up. Ends the run if nothing has come for [`STARTING`].
    pub async fn is_starting(&mut self, screen: &Screen, waited: Duration) -> Going<bool> {
        let is_opening = self.is_opening(screen);
        if !screen.blank && !is_opening {
            return Ok(false);
        }
        if waited < STARTING {
            return Ok(true);
        }
        let opened = self.trace.last().filter(|_| is_opening).and_then(|deed| match &deed.what {
            RouteDeed::Open { label, .. } => Some(plain(label, 40)),
            _ => None,
        });
        if let Some(app) = opened {
            return Err(Outcome::Failed(format!("{app} did not open within half a minute.")));
        }
        let app = self.in_front(screen).await?;
        Err(Outcome::Failed(format!("{app} has not shown anything for half a minute.")))
    }

    /// The route begins at the front door of the app, which is some steps back. Says whether the front door has been
    /// reached for certain, or nothing if there is no way back.
    pub async fn go_back(&mut self, screen: &Screen, package: &str) -> Going<Option<bool>> {
        if !screen.is_of(package) {
            return Ok(None);
        }
        self.landed(screen);
        let act =
            Act { aside: true, ..route_act(Gesture::Press(Key::Back), RouteDeed::Press(Key::Back), None) };
        if self.act(screen, act).await? != Did::Yes {
            return Ok(None);
        }
        let now = self.arrive().await?;
        if now.is_of(package) {
            return Ok(Some(false));
        }
        // One step too many. Now it begins at the front door.
        self.open_aside(&now, Gesture::open(package), package).await?;
        Ok(Some(true))
    }

    /// Going back has not led to the front door. Says whether the app could be opened there.
    pub async fn begin_anew(&mut self, screen: &Screen, package: &str) -> Going<bool> {
        if self.is_unsent(screen) {
            return Ok(false);
        }
        self.landed(screen);
        let gesture = Gesture::Open { package: package.to_owned(), afresh: true };
        Ok(self.open_aside(screen, gesture, package).await? == Did::Yes)
    }

    /// Opens an app only to get back on track, which is no part of a route.
    async fn open_aside(&mut self, screen: &Screen, gesture: Gesture, package: &str) -> Going<Did> {
        let deed = RouteDeed::Open { package: package.to_owned(), label: self.label(package).await? };
        self.act(screen, Act { aside: true, ..route_act(gesture, deed, None) }).await
    }
}

/// The app that was opened last is in front, and not merely still there from before.
pub fn has_opened(deed: &Deed, package: &str, screen: &Screen, waited: Duration) -> bool {
    let before = &deed.before;
    // It may have been in front already, and then nothing changes. But if it is to begin anew, or if what was in
    // front belonged to two apps, what can be seen may be about to go.
    let borrowed = !before.task.is_empty() && before.task != before.package;
    let may_be_old = before.is_of(package) && (deed.afresh || borrowed);
    let is_new = || {
        screen.generation != before.generation
            || landmarks::fingerprint(screen) != landmarks::fingerprint(before)
            || waited >= STILL
    };
    screen.is_of(package) && !screen.blank && (!may_be_old || is_new())
}

fn opens(deed: &Deed, package: &str) -> bool {
    matches!(&deed.what, RouteDeed::Open { package: opened, .. } if opened == package)
}

/// By this the run has come into the app: it was opened, or its icon was touched.
fn led_into(deed: &Deed, package: &str) -> bool {
    let arrived = deed.after.as_ref().is_some_and(|after| after.is_of(package));
    opens(deed, package) || !deed.before.is_of(package) && arrived
}
