//! When a model is not believed at once.
//!
//! Small models do some things that nearly always lead nowhere, and say that they are done when they are not. They are
//! told so, once for each reason. Whoever insists may have a reason of their own, so it is done then.

use std::collections::BTreeSet;

use tactotum_core::{
    gesture::Key,
    guard::asks_to_pay,
    route::{Looks, RouteDeed, find},
    run::{Outcome, Source},
    screen::{NodeId, Screen, tree::Tree},
    words::{comparable, quoted},
};

use crate::{
    asking::asks_something,
    effect::became,
    flight::{Flight, Going},
    hands::{Act, Did},
    obstacles::is_locked,
    trace::Deed,
    view::data,
    walk::target,
    wishes::Wish,
    work::{Asked, sentence},
};

const IDLE: &str = "You said that it was done, but nothing has been done yet. If the screen shows that the task is really \
                    done, say so again. Otherwise begin";
const UNSENT: &str = "You said that it was done, but what you have written is still in its field, so it has not been sent \
                      or saved. If it was to be, touch the button for that now. If not, say \"done\" again";
const UNSEEN: &str =
    "You said that it was done, but these words of the task have not been on any screen yet:";
const UNTOUCHED: &str =
    "You said that it was done, but there is something on the screen that nobody has touched yet:";
const NOT_PAID: &str = "You said that it was done, but this task needs something to be paid for, and nothing has been: \
                        that is up to the owner. Say \"done\" again with how far you have got, and do not say that \
                        anything was bought or ordered";
pub const NO_ANSWER: &str = "You wanted to write into a chat, and the task does not ask you to send anything. Nothing was \
                         sent. If you know what the owner wanted to know, answer \"done\" and say it there";
const LEAVING: &str = "You wanted to leave this page, which the last step has brought up. That was not done. If the task \
                       is done, answer \"done\". If not, look for the next step on this page";
const OWN_WORK: &str = "That would undo it, so it was not done. If everything is as the task wants it, answer \"done\". If \
                        not, do what is still missing";

impl Flight<'_> {
    /// Whether to tell the model that this is probably a mistake: leaving the page that it has just reached, or undoing
    /// what it has just done.
    pub fn has_second_thoughts(
        &mut self,
        wish: &Wish,
        node: Option<NodeId>,
        screen: &Screen,
        print: u64,
    ) -> bool {
        if let (Wish::Write { text, .. }, Some(node)) = (wish, node)
            && let Some(doubt) = self.writes_to_nobody(screen, node, text)
        {
            tracing::debug!(reason = "that field is for who gets it", "not done");
            self.note(&doubt);
            return true;
        }
        let Some(last) = self.trace.last().filter(|deed| !deed.was_in_vain() && !deed.aside) else {
            return false;
        };
        match (wish, node) {
            (Wish::Press(Key::Back | Key::Home), _)
                if matches!(last.what, RouteDeed::Tap(_) | RouteDeed::Open { .. }) =>
            {
                // The first time in a run, and whenever this page has been left like that before.
                let insists = self.asked_to_stay == Some(self.trace.len());
                // Once a message has gone out, there is nothing more to do on its page.
                let has_sent = self.sent.values().any(|at| at + 1 == self.trace.len());
                if !insists && !has_sent && (self.asked_to_stay.is_none() || self.left.contains(&print)) {
                    self.asked_to_stay = Some(self.trace.len());
                    tracing::debug!(reason = "it would leave the page that has just come up", "not done");
                    self.note(LEAVING);
                    return true;
                }
                self.left.insert(print);
                false
            }
            (Wish::Tap(_), Some(node)) => {
                let Some(state) = self.own_work(screen, node) else { return false };
                if self.circles.trying(print, "undo") > 0 {
                    return false;
                }
                tracing::debug!(reason = "it would undo what was just done", "not done");
                self.note(&format!("You wanted to touch something again that {state}. {OWN_WORK}"));
                true
            }
            _ => false,
        }
    }

    /// How a thing stands, if that is what this model has made of it.
    fn own_work(&self, screen: &Screen, id: NodeId) -> Option<String> {
        let tree = Tree::new(screen);
        let node = tree.node(id)?;
        if node.checkable {
            let is_it = |looks: &Looks| find(&tree, looks).is_some_and(|found| found.node == id);
            let own = |deed: &&Deed| {
                deed.known.is_none() && target(&deed.what).is_some_and(is_it) && deed.new_state().is_some()
            };
            let made = self.trace.iter().rev().find(own).and_then(Deed::new_state);
            return (made == Some(node.checked))
                .then(|| format!("is {} because of you", if node.checked { "ON" } else { "OFF" }));
        }
        // "Play" is "Pause" now.
        let last = self.trace.last().filter(|deed| deed.known.is_none())?;
        let (was, is) = became(last)?;
        let place = |deed: &Deed| {
            let before = Tree::new(&deed.before);
            find(&before, target(&deed.what)?)
                .and_then(|found| before.node(found.node))
                .map(|node| node.bounds)
        };
        (place(last) == Some(node.bounds)).then(|| {
            format!("says {} because you have touched {}", quoted(&data(is, 40)), quoted(&data(was, 40)))
        })
    }

    /// Whether to believe that the goal is reached.
    pub fn accept_done(&mut self, say: &str, screen: &Screen) -> Option<Asked> {
        let doubts = [
            self.steps.is_empty().then(|| ("nothing was done yet", IDLE.to_owned())),
            self.is_unsent(screen).then(|| ("a text is not sent yet", UNSENT.to_owned())),
            self.nothing_is_sent().map(|doubt| ("nothing has been sent", doubt)),
            self.is_for_the_till().then(|| ("nothing was paid", NOT_PAID.to_owned())),
            self.unseen(say, screen).map(|words| {
                let where_to = self.untouched(screen).map_or_else(
                    || "Look for them: scroll, or open the part of the app where they are".to_owned(),
                    |label| format!("Touch {label} and look there"),
                );
                let doubt =
                    format!("{UNSEEN} {words}. {where_to}. Only if that makes no sense, say \"done\" again");
                ("nobody has seen what it speaks of", doubt)
            }),
            self.untouched(screen).map(|label| {
                let doubt = format!(
                    "{UNTOUCHED} {label}. If the task needs it, touch it now. If not, say \"done\" again"
                );
                ("something that the task speaks of was not touched", doubt)
            }),
        ];
        // Each doubt is told once, whatever words it is about.
        let told = |doubt: &str| {
            let begin: String = doubt.chars().take(75).collect();
            self.history.iter().any(|line| line.contains(&begin))
        };
        if let Some((reason, doubt)) = doubts.into_iter().flatten().find(|(_, doubt)| !told(doubt)) {
            tracing::debug!(reason, "it does not count as done yet");
            self.note(&doubt);
            return None;
        }
        Some(Asked::Done(sentence(say, "Done.")))
    }

    /// The task cannot really be done, since money is out of bounds.
    pub fn is_for_the_till(&self) -> bool {
        // "Check" asks for something to be found out, and "check out" does not.
        let instructions =
            self.job.instructions.to_lowercase().replace("check out", "").replace("checkout", "");
        asks_to_pay(&self.job.instructions) && !asks_something(&instructions)
    }

    /// A model that was asked something is about to write the answer into the chat that it has read. The first time it is
    /// told where that belongs, and the owner is not bothered.
    pub fn answers_in_the_wrong_place(&self, source: Source) -> bool {
        let told = || self.history.iter().any(|line| line.contains(NO_ANSWER));
        source == Source::Model
            && asks_something(&self.job.instructions)
            && self.written().is_some_and(|text| {
                !comparable(&self.job.instructions).contains(&comparable(text)) && !told()
            })
    }

    /// The last thing that was written in this run.
    fn written(&self) -> Option<&str> {
        self.trace.iter().rev().find_map(|deed| match &deed.what {
            RouteDeed::Write { text, .. } => Some(text.trim()),
            _ => None,
        })
    }

    /// It can still be read in a field.
    pub fn is_unsent(&self, screen: &Screen) -> bool {
        let is_no_message = self.history.iter().any(|line| line.contains(NO_ANSWER));
        let still = |written: &str| {
            !written.is_empty()
                && screen.nodes.iter().any(|node| node.editable && node.text.trim() == written)
        };
        !is_no_message && self.written().is_some_and(still)
    }

    /// What the task and the model both speak of, although nobody has seen it: whoever says that the ceiling lamp is on
    /// should have come across a ceiling lamp. One such word may be chance, and if no word of the task has been seen, the
    /// phone speaks another language than its owner.
    fn unseen(&self, say: &str, screen: &Screen) -> Option<String> {
        if self.trace.iter().any(Deed::was_painted) {
            return None;
        }
        let mut seen = BTreeSet::new();
        let screens = self.trace.iter().flat_map(|deed| [Some(&deed.before), deed.after.as_ref()]).flatten();
        for node in screens.chain([screen]).flat_map(|screen| &screen.nodes) {
            for text in [&node.text, &node.description, &node.hint] {
                seen.extend(words(text));
            }
        }
        // That the name of the app could be read says nothing about the language.
        let labels = self.trace.iter().filter_map(|deed| match &deed.what {
            RouteDeed::Open { label, .. } => Some(label),
            RouteDeed::Tap(icon) => {
                let elsewhere = deed.after.as_ref().is_some_and(|after| after.package != deed.before.package);
                elsewhere.then_some(&icon.text)
            }
            _ => None,
        });
        let labels: BTreeSet<String> = labels.flat_map(|label| words(label)).collect();
        let task: BTreeSet<String> =
            words(&self.job.instructions).filter(|word| !labels.contains(word)).collect();
        let said: BTreeSet<String> = words(say).collect();
        let unseen: Vec<String> =
            task.intersection(&said).filter(|word| !seen.contains(*word)).map(|word| quoted(word)).collect();
        (unseen.len() >= 2 && !task.is_disjoint(&seen)).then(|| unseen.join(", "))
    }

    /// Something that nobody has touched, although it says what the task asks for: "Collect", "Play".
    fn untouched(&self, screen: &Screen) -> Option<String> {
        if asks_something(&self.job.instructions) {
            return None;
        }
        let task: BTreeSet<String> = all_words(&self.job.instructions).collect();
        let tree = Tree::new(screen);
        let touched: BTreeSet<NodeId> = self
            .trace
            .iter()
            .filter_map(|deed| find(&tree, target(&deed.what)?))
            .map(|found| found.node)
            .collect();
        screen
            .iter()
            .filter(|(id, node)| node.touchable() && node.enabled && !node.editable && !touched.contains(id))
            .filter(|(_, node)| !node.selected)
            // What a line is about comes first. "1 light on" behind it does not matter.
            .filter_map(|(id, _)| tree.texts(id).first().map(|text| (*text).to_owned()))
            .find(|label| {
                let mut label = all_words(label).peekable();
                label.peek().is_some_and(|word| word.chars().count() >= 4)
                    && label.all(|word| task.contains(&word))
            })
            .map(|label| quoted(&data(&label, 40)))
    }

    /// The model has touched something behind which only the owner can go on, such as a profile that wants a password.
    /// Most tasks do not need it, so the first time there is a way back.
    pub async fn turn_back(&mut self, screen: &Screen, outcome: &Outcome) -> Going<bool> {
        let Outcome::NeedsYou(why) = outcome else { return Ok(false) };
        let own = self.trace.last().is_some_and(|deed| {
            deed.known.is_none()
                && !deed.aside
                && matches!(deed.what, RouteDeed::Tap(_))
                && deed.before.package == screen.package
        });
        if !own || self.turned_back || is_locked(screen) {
            return Ok(false);
        }
        self.turned_back = true;
        let why = why.trim_end_matches('.').to_owned();
        let act = Act::back(format!("{why}, which only the owner can do."));
        if self.act(screen, act).await? != Did::Yes {
            return Ok(false);
        }
        self.note(&format!(
            "That was the wrong way: {why}, which only the owner can do. You are back on the page before. If the task can \
             be done without that, find another way. If not, answer \"ask_owner\""
        ));
        Ok(true)
    }
}

/// The longer words of a text. Short ones are in every sentence.
pub fn words(text: &str) -> impl Iterator<Item = String> {
    all_words(text).filter(|word| word.chars().count() >= 4)
}

fn all_words(text: &str) -> impl Iterator<Item = String> {
    text.split(|letter: char| !letter.is_alphanumeric()).filter(|word| !word.is_empty()).map(comparable)
}
