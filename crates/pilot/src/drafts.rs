//! Whose text stands in a field.
//!
//! A message only goes out if this run has written it, all of it. What its owner has begun to write is neither sent nor
//! touched, and what this run has written and not sent is taken out again before it ends. That goes for whatever the
//! guard calls sending: messages, posts, comments, mails and forms.

use std::time::Duration;

use tactotum_core::{
    gesture::{Gesture, Key, Target},
    guard::{Field, field_of, is_same, is_same_field, stands_in},
    route::{Looks, Route, RouteDeed, find},
    run::{Outcome, Source},
    screen::{Node, NodeId, Screen, tree::Tree},
    task::Allowed,
    words::quoted,
};
use tokio::time::Instant;

use crate::{
    asking::{quoted_texts, wants_it_unsent},
    flight::{Flight, Going},
    hands::{Act, Did},
    trace::{Deed, told},
    view::title,
    walk::route_act,
};

/// At the end of a run, the longest that is spent on taking our text out again.
const TIDYING: Duration = Duration::from_secs(10);
/// So many fields are emptied at most.
const MOST_FIELDS: usize = 5;

/// After so long, a text that still stands in its field has not been sent. Some apps only empty it once it has gone.
const GOING_OUT: Duration = Duration::from_secs(3);

/// A message for which the button was touched, or the enter key pressed.
#[derive(Debug, Clone)]
pub struct OnItsWay {
    /// The number of the deed.
    pub at: usize,
    /// In the words in which its owner was asked.
    pub what: String,
    pub since: Instant,
}

/// Who has written what stands in a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Whose {
    /// This run, and it is all there.
    Ours,
    /// This run, but it is not what was to be written.
    Garbled,
    /// Somebody else, most likely the owner.
    Theirs,
}

impl Flight<'_> {
    /// Writing would replace what somebody else has written and not sent yet.
    pub async fn spare_their_draft(&mut self, screen: &Screen, gesture: &Gesture) -> Going<()> {
        let Gesture::Write { target, text, .. } = gesture else { return Ok(()) };
        let id = field_of(screen, target.as_ref());
        let is_theirs = |(there, node): &(NodeId, &Node)| {
            Some(*there) == id && self.whose(node) == Whose::Theirs && !is_same(&node.text, text)
        };
        let theirs = self.guard.filled(screen).into_iter().find(is_theirs);
        match theirs {
            Some((id, _)) if self.guard.goes_to_somebody(screen, id) => Err(self.their_draft(screen).await?),
            _ => Ok(()),
        }
    }

    /// Something is about to be sent. Says what to tell the model if this run has not written it, and ends the run if
    /// somebody else has.
    pub async fn is_ours_to_send(&mut self, screen: &Screen) -> Going<Option<String>> {
        // Some apps send on a second page, on which the text can only be read.
        let of_the_same_app = |deed: &&Deed| deed.before.package == screen.package;
        let since_the_last = self.trace.iter().rev().take_while(|deed| !deed.sends);
        let earlier: Vec<Screen> =
            since_the_last.filter(of_the_same_app).map(|deed| deed.before.clone()).collect();
        let Some(page) =
            [screen].into_iter().chain(&earlier).find(|page| !self.guard.filled(page).is_empty())
        else {
            return Ok(None);
        };
        let filled = self.guard.filled(page);
        let not_ours = || filled.iter().filter(|(_, node)| self.whose(node) != Whose::Ours);
        // What the task speaks of may be left over from a run that was cut off.
        let is_theirs =
            |node: &Node| self.whose(node) == Whose::Theirs && !stands_in(&node.text, &self.job.instructions);
        if not_ours().any(|(_, node)| is_theirs(node)) {
            return Err(self.their_draft(page).await?);
        }
        Ok(not_ours().next().map(|(_, node)| {
            tracing::debug!(reason = "the text in the field was not written in this run", "not done");
            let field = if node.hint.is_empty() { "the field".to_owned() } else { quoted(&node.hint) };
            format!(
                "Nothing was sent, because what stands in {field} was not written by you in this run, or not all of it. \
                 First use \"write\" on {field} with all of the text, even if it says the same already. Then send it"
            )
        }))
    }

    /// Whether the last message has really gone. In many apps the enter key does not send, and in some it begins a new
    /// line. Then nothing was sent, whatever it looked like: the owner's "yes" still counts, and the text is still ours to
    /// take out again.
    pub async fn has_gone(&mut self) -> Going<bool> {
        let Some(OnItsWay { at, what, since }) = self.on_its_way.clone() else { return Ok(true) };
        loop {
            let screen = self.look().await?;
            let Some(broken) = self.still_stands(&screen, at) else {
                self.on_its_way = None;
                return Ok(true);
            };
            if broken || since.elapsed() >= GOING_OUT {
                break;
            }
            self.settle_shortly().await?;
        }
        self.on_its_way = None;
        self.sent.remove(&what);
        self.granted = Some(what);
        if let Some(deed) = self.trace.get_mut(at) {
            (deed.sends, deed.stuck) = (false, true);
            // A key that does not send is no step of a route either.
            deed.aside |= deed.what == RouteDeed::Press(Key::Enter);
        }
        tracing::debug!(at, "nothing has been sent: the text still stands in its field");
        self.note("(Nothing has been sent by that: the text still stands in its field)");
        Ok(false)
    }

    /// The text that was to be sent by this deed can still be read in its field, and nowhere else. Says whether a new line
    /// has been begun in it.
    fn still_stands(&self, screen: &Screen, at: usize) -> Option<bool> {
        let before = &self.trace.get(at)?.before;
        if before.package != screen.package {
            return None;
        }
        // Whom it is for may go on standing there, and says nothing about the message.
        let ours = |screen: &Screen| {
            let filled = self.guard.filled(screen).into_iter();
            let mut ours = filled
                .map(|(id, node)| (self.guard.field(screen, id), id, node))
                .filter(|(field, id, node)| {
                    *field != Field::Recipient
                        && self.whose(node) != Whose::Theirs
                        && self.guard.goes_to_somebody(screen, *id)
                })
                .collect::<Vec<_>>();
            ours.sort_by_key(|(field, ..)| *field != Field::Message);
            ours.first().map(|(_, _, node)| node.text.clone())
        };
        let (was, is) = (ours(before)?, ours(screen)?);
        let copies = |screen: &Screen| {
            screen.nodes.iter().filter(|node| !node.editable && is_same(node.says(), &was)).count()
        };
        let still = is_same(&was, &is) && copies(screen) <= copies(before);
        still.then(|| is.lines().count() > was.lines().count() || is.ends_with('\n') && !was.ends_with('\n'))
    }

    /// An app has put something behind our text, such as a new line. Writes it once more, so that exactly the text is
    /// sent. Says whether anything was done.
    pub async fn straighten(&mut self, screen: &Screen) -> Going<bool> {
        let written = |text: &str| {
            self.trace.iter().rev().find_map(|deed| match &deed.what {
                RouteDeed::Write { text: ours, .. } if is_same(ours, text) => Some(ours.clone()),
                _ => None,
            })
        };
        let frayed = self.guard.filled(screen).into_iter().find_map(|(id, node)| {
            let ours = written(&node.text)?;
            (node.text != ours && node.text.trim() == ours.trim()).then_some((id, ours))
        });
        let Some((id, text)) = frayed.filter(|(_, text)| !self.straightened.contains(text)) else {
            return Ok(false);
        };
        let Some(field) = Looks::of(&Tree::new(screen), id) else { return Ok(false) };
        let gesture = Gesture::Write { target: Some(Target::Node(id)), text: text.clone(), replace: true };
        let Ok(cleared) = self.guard.clear(screen, gesture.clone(), &self.job.allowed) else {
            return Ok(false);
        };
        self.landed(screen);
        let deed = RouteDeed::Write { field, text: text.clone(), replace: true };
        // Some apps do it every time, and then it has to do.
        self.straightened.insert(text);
        let act = Act { aside: true, ..route_act(gesture, deed, None) };
        self.perform(&cleared, screen, act, false).await?;
        self.arrive().await?;
        Ok(true)
    }

    /// The very words of the task stand in the field already, left over from a run that was cut off. Writes them once more,
    /// so that they are ours. Says whether anything was done.
    pub async fn take_over(&mut self, screen: &Screen, source: Source) -> Going<bool> {
        let wanted = quoted_texts(&self.job.instructions);
        let left = self.guard.filled(screen).into_iter().find_map(|(id, node)| {
            let text = wanted.iter().find(|text| is_same(text, &node.text))?;
            (self.whose(node) == Whose::Theirs).then(|| (id, (*text).to_owned()))
        });
        let Some((id, text)) = left else { return Ok(false) };
        let Some(field) = Looks::of(&Tree::new(screen), id) else { return Ok(false) };
        let gesture = Gesture::Write { target: Some(Target::Node(id)), text: text.clone(), replace: true };
        let Ok(cleared) = self.guard.clear(screen, gesture.clone(), &self.job.allowed) else {
            return Ok(false);
        };
        self.landed(screen);
        let deed = RouteDeed::Write { field, text, replace: true };
        let words = told(&deed);
        // This is a step like any other: on another day the field will be empty.
        let act = Act { source, ..route_act(gesture, deed, None) };
        if self.perform(&cleared, screen, act, false).await? != Did::Yes {
            return Ok(false);
        }
        self.note(&words);
        self.arrive().await?;
        Ok(true)
    }

    /// A step of a route that sends, although neither this run nor the rest of the route writes anything.
    pub fn would_send_unwritten(&self, route: &Route, at: usize, screen: &Screen, gesture: &Gesture) -> bool {
        let writes = |deed: &RouteDeed| matches!(deed, RouteDeed::Write { text, .. } if !text.is_empty());
        let is_written = || {
            self.trace.iter().any(|deed| writes(&deed.what))
                || route.steps[at + 1..].iter().any(|step| writes(&step.deed))
        };
        self.guard.is_sending(screen, gesture) && !is_written()
    }

    /// The model is about to leave a page on which it has written something and not sent it.
    pub fn forgets_a_message(&self, screen: &Screen, gesture: &Gesture) -> bool {
        let leaves = match gesture {
            // With the keyboard open, "back" only closes that.
            Gesture::Press(Key::Back) => !screen.keyboard,
            Gesture::Press(Key::Home | Key::Recents) | Gesture::Open { .. } => true,
            _ => false,
        };
        leaves && !wants_it_unsent(&self.job.instructions) && self.our_draft(screen).is_some()
    }

    /// Takes what this run has written and not sent out of the fields again. Not if somebody else has taken over the
    /// phone, and not if a draft was all that was wanted.
    pub async fn tidy_up(&mut self, outcome: Outcome) -> Outcome {
        let wanted = matches!(outcome, Outcome::Done(_)) && wants_it_unsent(&self.job.instructions);
        if matches!(outcome, Outcome::Stopped(_)) || wanted {
            return outcome;
        }
        let tidying = async {
            self.has_gone().await?;
            if self.unsent().is_empty() { Ok(()) } else { self.empty_our_fields().await }
        };
        let emptied = tokio::time::timeout(TIDYING, tidying).await;
        if let Ok(Err(why)) = &emptied {
            tracing::warn!(?why, "a text could not be taken out of its field again");
        }
        match self.where_ours_is_left().await {
            Some(left) => with(outcome, &left),
            None => outcome,
        }
    }

    /// What is left of this run on the phone, if anything: said where nothing can be done about it any more.
    pub async fn where_ours_is_left(&mut self) -> Option<String> {
        // What became of the last message nobody has seen. If it stood there afterwards, it has not gone.
        if let Some(OnItsWay { at, .. }) = self.on_its_way.take()
            && self
                .trace
                .get(at)
                .and_then(|deed| deed.after.clone())
                .is_some_and(|after| self.still_stands(&after, at).is_some())
        {
            self.trace[at].sends = false;
        }
        let last = self.trace.last().and_then(|deed| deed.after.as_ref());
        // If its field is empty now, it has gone some way that nobody has recognised.
        let is_gone = |deed: &Deed| {
            let RouteDeed::Write { field, .. } = &deed.what else { return true };
            last.filter(|now| title(now) == title(&deed.before)).is_some_and(|now| {
                let tree = Tree::new(now);
                let there = find(&tree, field).and_then(|found| tree.node(found.node));
                there.is_some_and(|node| node.text.trim().is_empty() || node.text == node.hint)
            })
        };
        let page = self.unsent().into_iter().rfind(|deed| !is_gone(deed)).map(|deed| deed.before.clone())?;
        let place = self.in_context(&page, "What I had written").await.ok()?;
        Some(format!("{place} was not sent and may still stand in its field."))
    }

    /// Empties every field that holds a message of this run.
    pub async fn empty_our_fields(&mut self) -> Going<()> {
        for _ in 0..MOST_FIELDS {
            let screen = self.look().await?;
            let Some((id, text)) = self.our_draft(&screen) else { break };
            let Some(field) = Looks::of(&Tree::new(&screen), id) else { break };
            let gesture =
                Gesture::Write { target: Some(Target::Node(id)), text: String::new(), replace: true };
            let deed = RouteDeed::Write { field, text: String::new(), replace: true };
            // Emptying a field sends nothing and costs nothing, but the guard has the last word here as well.
            let Ok(cleared) = self.guard.clear(&screen, gesture.clone(), &Allowed::default()) else { break };
            self.landed(&screen);
            let act = Act { aside: true, ..route_act(gesture, deed, None) };
            if self.perform(&cleared, &screen, act, false).await? != Did::Yes {
                self.settle_shortly().await?;
                continue;
            }
            self.note("What you had written and not sent was taken out of the field again");
            let now = self.arrive().await?;
            if self.our_draft(&now).is_none() {
                self.withdrawn.push((self.trace.len(), text));
            }
        }
        Ok(())
    }

    /// A message of this run that can be read in its field.
    fn our_draft(&self, screen: &Screen) -> Option<(NodeId, String)> {
        let ours =
            self.guard.filled(screen).into_iter().filter(|(_, node)| self.whose(node) != Whose::Theirs);
        ours.map(|(id, node)| (id, node.text.clone()))
            .find(|(id, _)| self.guard.goes_to_somebody(screen, *id))
    }

    /// The messages that were written since something was sent, and not taken back.
    fn unsent(&self) -> Vec<&Deed> {
        let since = self.trace.iter().rposition(|deed| deed.sends).map_or(0, |at| at + 1);
        let is_message = |(at, deed): &(usize, &Deed)| {
            let RouteDeed::Write { field, text, .. } = &deed.what else { return false };
            let goes = |screen: &Screen| {
                find(&Tree::new(screen), field)
                    .is_some_and(|found| self.guard.goes_to_somebody(screen, found.node))
            };
            !text.is_empty()
                && !self.withdrawn.iter().any(|(when, gone)| when > at && is_same(gone, text))
                // The button may only have come with the first letter.
                && (goes(&deed.before) || deed.after.as_ref().is_some_and(goes))
        };
        self.trace.iter().enumerate().skip(since).filter(is_message).map(|(_, deed)| deed).collect()
    }

    /// Who has written what stands in this field.
    pub fn whose(&self, node: &Node) -> Whose {
        let wrote = |text: &str| {
            self.trace.iter().any(|deed| match &deed.what {
                RouteDeed::Write { text: ours, .. } => is_same(ours, text),
                _ => false,
            })
        };
        if wrote(&node.text) {
            return Whose::Ours;
        }
        // What the app has made of it: of "Robin", for example, the address of Robin.
        let there = |screen: &Screen| {
            screen
                .nodes
                .iter()
                .find(|other| is_same_field(node, other))
                .map(|field| field.text.trim().to_owned())
                .unwrap_or_default()
        };
        for deed in self.trace.iter().rev() {
            let Some(after) = &deed.after else { continue };
            let before = there(&deed.before);
            if there(after) != node.text.trim() || before == node.text.trim() {
                continue;
            }
            return match &deed.what {
                RouteDeed::Write { .. } => Whose::Garbled,
                _ if wrote(&before) && stands_in(&before, &node.text) => Whose::Ours,
                _ => Whose::Theirs,
            };
        }
        Whose::Theirs
    }

    async fn their_draft(&mut self, screen: &Screen) -> Going<Outcome> {
        let draft = self.in_context(screen, "There is a draft of yours").await?;
        Ok(Outcome::NeedsYou(format!(
            "{draft}. I have not touched it, and nothing was sent. Send it or delete it, and then start the task again."
        )))
    }
}

pub fn with(outcome: Outcome, more: &str) -> Outcome {
    let add = |said: String| format!("{said} {more}");
    match outcome {
        Outcome::Done(said) => Outcome::Done(add(said)),
        Outcome::Failed(said) => Outcome::Failed(add(said)),
        Outcome::Money(said) => Outcome::Money(add(said)),
        Outcome::NeedsYou(said) => Outcome::NeedsYou(add(said)),
        Outcome::Declined(said) => Outcome::Declined(add(said)),
        Outcome::Stopped(said) => Outcome::Stopped(add(said)),
        other @ Outcome::Skipped(_) => other,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test that cannot go on should stop")]
mod tests {
    use jiff::civil::date;
    use tactotum_core::{guard::Guard, route::Looks, screen::Rect};
    use tactotum_testkit::FakePhone;

    use super::*;
    use crate::{Alone, Job, Limits, Models};

    /// Fields with what is in them, and below them buttons.
    fn page(fields: &[(&str, &str)], buttons: &[&str]) -> Screen {
        let mut screen = Screen { package: "com.example.post".into(), ..Screen::default() };
        let whole = Rect { left: 0, top: 0, right: 1_000, bottom: 2_000 };
        screen.nodes.push(Node {
            class: "FrameLayout".into(),
            bounds: whole,
            enabled: true,
            ..Node::default()
        });
        let mut top = 0;
        let mut add = |node: Node| {
            top += 100;
            let bounds = Rect { left: 0, top, right: 1_000, bottom: top + 90 };
            screen.nodes.push(Node {
                parent: Some(NodeId(0)),
                bounds,
                clickable: true,
                enabled: true,
                ..node
            });
        };
        for (hint, text) in fields {
            let (hint, text) = ((*hint).to_owned(), (*text).to_owned());
            add(Node { class: "EditText".into(), editable: true, hint, text, ..Node::default() });
        }
        for text in buttons {
            add(Node { class: "Button".into(), text: (*text).to_owned(), ..Node::default() });
        }
        screen
    }

    fn deed(what: RouteDeed, before: &Screen, after: &Screen) -> Deed {
        let act = route_act(Gesture::Press(Key::Home), what, None);
        Deed { after: Some(after.clone()), ..act.into_deed(before, false) }
    }

    /// Writes into the first field with this hint.
    fn wrote(before: &Screen, after: &Screen, into: &str, text: &str) -> Deed {
        let (id, _) = before.iter().find(|(_, node)| node.hint == into).unwrap();
        let field = Looks::of(&Tree::new(before), id).unwrap();
        deed(RouteDeed::Write { field, text: text.into(), replace: true }, before, after)
    }

    /// What is said if this is about to be sent after these deeds, or how the run ends.
    async fn sends(trace: Vec<Deed>, now: &Screen) -> Result<Option<String>, Outcome> {
        let (phone, models, guard) = (FakePhone::default(), Models::default(), Guard::default());
        let mut flight = Flight::new(job(), &phone, &models, &guard, &Alone);
        flight.trace = trace;
        flight.is_ours_to_send(now).await
    }

    async fn writes(now: &Screen, into: &str, text: &str) -> Result<(), Outcome> {
        let (phone, models, guard) = (FakePhone::default(), Models::default(), Guard::default());
        let mut flight = Flight::new(job(), &phone, &models, &guard, &Alone);
        let (id, _) = now.iter().find(|(_, node)| node.hint == into).unwrap();
        let target = Some(Target::Node(id));
        flight.spare_their_draft(now, &Gesture::Write { target, text: text.into(), replace: true }).await
    }

    fn job() -> Job {
        Job {
            instructions: "Write to Robin about the delivery".into(),
            allowed: Allowed::default(),
            route: None,
            memory: None,
            now: date(2026, 3, 9).at(7, 30, 0, 0),
            unattended: false,
            limits: Limits::default(),
        }
    }

    #[tokio::test(start_paused = true)]
    async fn every_field_of_a_mail_must_be_ours() {
        let empty = page(&[("To", ""), ("Subject", ""), ("Compose email", "")], &["Send"]);
        let one = page(&[("To", "Robin"), ("Subject", ""), ("Compose email", "")], &["Send"]);
        // The app has put the address in the place of the name.
        let robin = "Robin <robin@example.com>, ";
        let chosen = page(&[("To", robin), ("Subject", ""), ("Compose email", "")], &["Send"]);
        let text = "The parcel is here";
        let full = page(&[("To", robin), ("Subject", "Parcel"), ("Compose email", text)], &["Send"]);
        let trace = vec![
            wrote(&empty, &one, "To", "Robin"),
            deed(RouteDeed::Tap(Looks::default()), &one, &chosen),
            wrote(&chosen, &full, "Subject", "Parcel"),
            wrote(&chosen, &full, "Compose email", text),
        ];
        assert_eq!(sends(trace.clone(), &full).await, Ok(None));
        assert!(matches!(sends(trace[..2].to_vec(), &full).await, Err(Outcome::NeedsYou(_))));
        assert!(matches!(sends(Vec::new(), &chosen).await, Err(Outcome::NeedsYou(_))));
    }

    #[tokio::test(start_paused = true)]
    async fn posts_comments_and_forms_are_treated_like_messages() {
        for (hint, button) in [("What's happening?", "Post"), ("Add a comment…", "Reply"), ("Name", "Submit")]
        {
            let theirs = page(&[(hint, "I am still angry")], &[button]);
            assert!(matches!(sends(Vec::new(), &theirs).await, Err(Outcome::NeedsYou(_))), "{button}");
            assert!(matches!(writes(&theirs, hint, "Hello").await, Err(Outcome::NeedsYou(_))), "{button}");
            let empty = page(&[(hint, "")], &[button]);
            let ours = page(&[(hint, "Hello")], &[button]);
            assert_eq!(sends(vec![wrote(&empty, &ours, hint, "Hello")], &ours).await, Ok(None), "{button}");
            // Somebody, or a keyboard that knows better, has added something.
            let more = page(&[(hint, "Hello you")], &[button]);
            let garbled = sends(vec![wrote(&empty, &more, hint, "Hello")], &more).await;
            assert!(garbled.unwrap().unwrap().starts_with("Nothing was sent"), "{button}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_text_that_is_sent_on_the_next_page_counts_as_well() {
        let theirs = page(&[("Write a caption…", "I am still angry")], &["Next"]);
        let last = page(&[], &["Share"]);
        let next = || deed(RouteDeed::Tap(Looks::default()), &theirs, &last);
        assert!(matches!(sends(vec![next()], &last).await, Err(Outcome::NeedsYou(_))));
        assert_eq!(sends(Vec::new(), &last).await, Ok(None), "there is no text at all");
    }

    #[tokio::test(start_paused = true)]
    async fn what_goes_to_nobody_may_be_replaced() {
        let alarm = page(&[("Label", "Work")], &["Save"]);
        assert_eq!(writes(&alarm, "Label", "Gym").await, Ok(()));
        let search = page(&[("Search messages", "Mum"), ("Message", "")], &["Send"]);
        assert_eq!(writes(&search, "Search messages", "Robin").await, Ok(()));
        assert_eq!(sends(Vec::new(), &search).await, Ok(None));
    }

    #[tokio::test(start_paused = true)]
    async fn for_whom_it_was_may_go_on_standing_there() {
        let empty = page(&[("To", ""), ("Message", "")], &["Send"]);
        let to = page(&[("To", "Robin"), ("Message", "")], &["Send"]);
        let full = page(&[("To", "Robin"), ("Message", "See you")], &["Send"]);
        let (phone, models, guard) = (FakePhone::default(), Models::default(), Guard::default());
        let mut flight = Flight::new(job(), &phone, &models, &guard, &Alone);
        flight.trace = vec![wrote(&empty, &to, "To", "Robin"), wrote(&to, &full, "Message", "See you")];
        let send =
            |after: &Screen| Deed { sends: true, ..deed(RouteDeed::Tap(Looks::default()), &full, after) };
        flight.trace.push(send(&to));
        assert_eq!(flight.still_stands(&to, 2), None, "it has gone");
        assert_eq!(flight.still_stands(&full, 2), Some(false), "it has not");
        let tap = Gesture::Tap(Target::Node(NodeId(3)));
        let what = flight.sending(&full, &tap, "Tap “Send”").await.unwrap().unwrap();
        assert!(what.starts_with("Send “See you”"), "{what}");
    }
}
