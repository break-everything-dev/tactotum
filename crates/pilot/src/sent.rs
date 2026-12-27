//! Whether something has gone out to somebody, when the task wants that.
//!
//! A message that nobody has got is bad. To be told that it was sent is worse, because then nobody looks.

use tactotum_core::{
    guard::{Field, asks_to_send, claims_to_have_sent, is_same, only_perhaps},
    route::{RouteDeed, find},
    run::Outcome,
    screen::{Node, NodeId, Screen, tree::Tree},
    words::quoted,
};

use crate::{
    asking::{quoted_texts, wants_it_unsent},
    drafts::{Whose, with},
    flight::Flight,
    trace::Deed,
};

const NOT_SENT: &str = "You said that it was done, but nothing has been sent yet: the text has to stand in the field \
                        for messages, and then the button that sends has to be touched";
const FOR_WHOM: &str = "That field only says who gets the message";

impl Flight<'_> {
    /// The task wants something to go out to other people, and not only a draft.
    pub fn wants_to_send(&self) -> bool {
        asks_to_send(&self.job.instructions) && !wants_it_unsent(&self.job.instructions)
    }

    /// Something has gone out in this run: a text has left its field, or, if no message was written, something else was
    /// touched that reaches other people, such as the button for a call.
    pub fn has_sent(&self) -> bool {
        let writes = |deed: &Deed| {
            let RouteDeed::Write { field, text, .. } = &deed.what else { return false };
            let is_message = |screen: &Screen| {
                find(&Tree::new(screen), field)
                    .is_some_and(|found| self.guard.field(screen, found.node) == Field::Message)
            };
            !text.is_empty() && (is_message(&deed.before) || deed.after.as_ref().is_some_and(is_message))
        };
        // "Reply" reaches nobody yet, it only opens a field for the answer.
        let empty_fields = |screen: &Screen| {
            let is_empty = |(id, node): &(NodeId, &Node)| {
                node.editable
                    && (node.text.trim().is_empty() || node.text == node.hint)
                    && self.guard.field(screen, *id) == Field::Message
            };
            screen.iter().filter(is_empty).count()
        };
        let only_opens = |deed: &Deed| {
            deed.after.as_ref().is_some_and(|after| empty_fields(after) > empty_fields(&deed.before))
        };
        !self.sent.is_empty()
            || !self.trace.iter().any(writes) && self.trace.iter().any(|deed| deed.sends && !only_opens(deed))
    }

    /// For a run that has not got to its end: what has gone out all the same. Whoever is not told starts the task again, and
    /// somebody gets the message twice.
    pub fn with_what_has_gone(&self, outcome: Outcome) -> Outcome {
        if matches!(outcome, Outcome::Done(_) | Outcome::Skipped(_)) {
            return outcome;
        }
        let has_gone = |at: &usize| self.trace.get(*at).is_some_and(|deed| deed.sends);
        let gone: Vec<&str> = self
            .sent
            .iter()
            .filter(|(_, at)| has_gone(at))
            .map(|(what, _)| what.strip_prefix("Send ").unwrap_or(what))
            .collect();
        if gone.is_empty() {
            return outcome;
        }
        let gone = gone.join(" and ");
        with(outcome, &format!("Sent before that: {gone}. Look there before you start the task again."))
    }

    /// Whoever wants something to be sent must never hear that it is done if nothing has gone out, whatever a model says
    /// and whatever a route has led to.
    pub fn done_without_sending(&mut self, say: String) -> Outcome {
        if !self.wants_to_send() || self.has_sent() {
            return Outcome::Done(say);
        }
        tracing::debug!(reason = "nothing has been sent", "it does not count as done");
        if only_perhaps(&self.job.instructions) && !claims_to_have_sent(&say) {
            // "If it rains, send Robin a message". Today it does not, and whoever reads this should know what that meant.
            return Outcome::Done(format!("{say} Nothing was sent."));
        }
        self.is_false = true;
        Outcome::Failed("I could not send it: nothing has gone out in this run.".into())
    }

    /// What to tell a model that says that it is done, although nothing has been sent.
    pub fn nothing_is_sent(&self) -> Option<String> {
        if !self.wants_to_send() || self.has_sent() {
            return None;
        }
        let last = self.trace.iter().rev().find_map(|deed| match &deed.what {
            RouteDeed::Write { field, text, .. } if !text.is_empty() => {
                Some(format!(" You have written {} into {}.", quoted(text), quoted(field.called())))
            }
            _ => None,
        });
        let perhaps = if only_perhaps(&self.job.instructions) {
            " If nothing has to be sent today, say \"done\" again and why"
        } else {
            ""
        };
        Some(format!("{NOT_SENT}.{}{perhaps}", last.unwrap_or_default()))
    }

    /// A model is about to write a message where it says for whom it is. Says so, once.
    pub fn writes_to_nobody(&self, screen: &Screen, id: NodeId, text: &str) -> Option<String> {
        if self.guard.field(screen, id) != Field::Recipient
            || self.history.iter().any(|line| line.contains(FOR_WHOM))
        {
            return None;
        }
        let words = text.split_whitespace().count();
        let is_quoted = quoted_texts(&self.job.instructions).iter().any(|quoted| is_same(quoted, text));
        // Somebody else was written there a moment ago, and would be gone.
        let replaces = screen.node(id).is_some_and(|node| {
            !node.text.trim().is_empty() && !is_same(&node.text, text) && self.whose(node) != Whose::Theirs
        });
        if !(words >= 3 || is_quoted && words >= 2 || replaces) {
            return None;
        }
        let of_the_message = screen.iter().find(|(id, _)| self.guard.field(screen, *id) == Field::Message);
        let where_to = of_the_message.map_or_else(
            || "The field for the message comes once it is clear who gets it".to_owned(),
            |(_, node)| format!("The message belongs into {}", quoted(&node.hint)),
        );
        let field = screen.node(id).map(|node| quoted(&node.hint)).unwrap_or_default();
        Some(format!("{FOR_WHOM}: {field}. Nothing was written. {where_to}"))
    }
}
