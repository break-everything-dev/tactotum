//! What a program has written itself, and may therefore send.
//!
//! The same rule holds for tasks: only what we have written goes out, and what somebody else has begun to write is
//! neither sent nor touched. A task knows what it has written from its own trace. A program is known by its connection,
//! so what it has written is forgotten as soon as it leaves.

use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, PoisonError};

use tactotum_core::gesture::{Gesture, Key};
use tactotum_core::guard::{Guard, field_of, is_same, is_same_field, stands_in};
use tactotum_core::phone::PhoneId;
use tactotum_core::screen::{Node, Screen};
use tactotum_protocol::Failure;

use crate::store::failure;

/// So many texts are remembered of a program that stays.
const TEXTS: usize = 100;

/// Who asks: one connection, and what it has written on which phone.
#[derive(Default)]
pub struct Caller(Mutex<HashMap<PhoneId, Written>>);

#[derive(Default)]
struct Written {
    /// What it has written, and what the app has made of it: of "Robin", for example, the address of Robin.
    ours: VecDeque<String>,
    /// What stood there after it had written something else, because of a keyboard that knows better. It may write that
    /// again, but not send it.
    spoiled: VecDeque<String>,
    /// The last page with something in its fields, since something was sent.
    page: Option<Filled>,
}

struct Filled {
    package: String,
    texts: Vec<String>,
}

impl Caller {
    /// Refuses to send what this program has not written, and to write over it.
    pub fn may(
        &self,
        phone: &PhoneId,
        guard: &Guard,
        screen: &Screen,
        gesture: &Gesture,
    ) -> Result<(), Failure> {
        let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let written = known.entry(phone.clone()).or_default();
        let filled = guard.filled(screen);
        if !filled.is_empty() {
            let texts = filled.iter().map(|(_, node)| node.text.clone()).collect();
            written.page = Some(Filled { package: screen.package.clone(), texts });
        }
        let changed = match gesture {
            Gesture::Write { target, .. } => Some(field_of(screen, target.as_ref())),
            Gesture::Press(Key::Backspace) => Some(field_of(screen, None)),
            _ => None,
        };
        let is_theirs = if let Some(field) = changed {
            let there = filled.iter().find(|(id, _)| Some(*id) == field);
            there.is_some_and(|(id, node)| !written.knows(&node.text) && guard.goes_to_somebody(screen, *id))
        } else {
            // Some apps send on a second page, on which the text can only be read.
            let page = written.page.as_ref().filter(|page| page.package == screen.package);
            page.is_some_and(|page| page.texts.iter().any(|text| !written.has_written(text)))
                && guard.is_sending(screen, gesture)
        };
        if is_theirs {
            return Err(failure(
                "there is a draft that is not yours in this field",
                "Leave it as it is, and tell the owner of the phone, who can send it or delete it.",
            ));
        }
        Ok(())
    }

    /// Whether it matters what the screen shows after this gesture.
    pub fn wants_to_see(&self, phone: &PhoneId, gesture: &Gesture) -> bool {
        let known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        matches!(gesture, Gesture::Write { .. })
            || known.get(phone).is_some_and(|written| !written.ours.is_empty())
    }

    /// Remembers what was written, and what has become of it.
    pub fn has_done(
        &self,
        phone: &PhoneId,
        guard: &Guard,
        before: &Screen,
        gesture: &Gesture,
        after: Option<&Screen>,
    ) {
        let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let written = known.entry(phone.clone()).or_default();
        let now = |field: &Node| {
            let same = after?.nodes.iter().find(|node| is_same_field(field, node))?;
            Some(same.text.clone()).filter(|text| !text.trim().is_empty() && *text != same.hint)
        };
        if let Gesture::Write { target, text, replace } = gesture {
            let field = field_of(before, target.as_ref()).and_then(|id| before.node(id));
            let Some(field) = field.filter(|field| !field.password) else { return };
            let is_added = !replace && field.text != field.hint && written.has_written(&field.text);
            let whole = if is_added { format!("{}{text}", field.text) } else { text.clone() };
            if let Some(text) = now(field).filter(|text| !is_same(text, &whole)) {
                keep(&mut written.spoiled, text);
            }
            keep(&mut written.ours, whole);
            return;
        }
        let is_shorter = *gesture == Gesture::Press(Key::Backspace);
        for (_, field) in guard.filled(before) {
            if written.has_written(&field.text)
                && let Some(text) = now(field).filter(|text| is_shorter || stands_in(&field.text, text))
                && !written.has_written(&text)
            {
                keep(&mut written.ours, text);
            }
        }
        if guard.is_sending(before, gesture) {
            written.page = None;
        }
    }
}

impl Written {
    fn has_written(&self, text: &str) -> bool {
        self.ours.iter().any(|ours| is_same(ours, text))
    }

    fn knows(&self, text: &str) -> bool {
        self.has_written(text) || self.spoiled.iter().any(|spoiled| is_same(spoiled, text))
    }
}

fn keep(texts: &mut VecDeque<String>, text: String) {
    if texts.len() == TEXTS {
        texts.pop_front();
    }
    texts.push_back(text);
}

#[cfg(test)]
mod tests {
    use tactotum_core::gesture::Target;
    use tactotum_core::screen::{NodeId, Rect};

    use super::*;

    /// A page with these fields, and a button below them.
    fn page(fields: &[(&str, &str)], button: &str) -> Screen {
        let field = |(hint, text): &(&str, &str)| Node {
            class: "EditText".into(),
            hint: (*hint).into(),
            text: (*text).into(),
            editable: true,
            ..Node::default()
        };
        let button = Node { class: "Button".into(), text: button.into(), clickable: true, ..Node::default() };
        let mut nodes: Vec<Node> = fields.iter().map(field).chain([button]).collect();
        for (node, top) in nodes.iter_mut().zip((100..).step_by(200)) {
            node.bounds = Rect { left: 40, top, right: 1000, bottom: top + 120 };
            node.enabled = true;
        }
        Screen { package: "com.example.mail".into(), nodes, ..Screen::default() }
    }

    fn tap(id: u32) -> Gesture {
        Gesture::Tap(Target::Node(NodeId(id)))
    }

    #[test]
    fn a_draft_does_not_go_out_on_the_next_page_either() {
        let (phone, guard, program) = (PhoneId("made-up".into()), Guard::default(), Caller::default());
        let (first, second) = (page(&[("Write a caption…", "I am angry")], "Next"), page(&[], "Share"));
        assert!(program.may(&phone, &guard, &second, &tap(0)).is_ok(), "there is no text at all");
        program.may(&phone, &guard, &first, &tap(1)).unwrap();
        program.has_done(&phone, &guard, &first, &tap(1), Some(&second));
        assert!(program.may(&phone, &guard, &second, &tap(0)).is_err());
    }

    #[test]
    fn what_the_app_makes_of_a_name_belongs_to_the_program_and_what_a_keyboard_makes_of_it_is_written_again()
    {
        let (phone, guard, program) = (PhoneId("made-up".into()), Guard::default(), Caller::default());
        let to = |text: &str| page(&[("To", text)], "Send");
        let write = |text: &str| Gesture::Write {
            target: Some(Target::Node(NodeId(0))),
            text: text.into(),
            replace: true,
        };
        program.has_done(&phone, &guard, &to(""), &write("Robin"), Some(&to("Rubin")));
        assert!(program.may(&phone, &guard, &to("Rubin"), &tap(1)).is_err(), "nobody has written that");
        program.may(&phone, &guard, &to("Rubin"), &write("Robin")).unwrap();
        program.has_done(&phone, &guard, &to("Rubin"), &write("Robin"), Some(&to("Robin")));
        let address = to("Robin <robin@example.com>");
        assert!(program.may(&phone, &guard, &address, &tap(1)).is_err(), "somebody has changed it");
        program.has_done(&phone, &guard, &to("Robin"), &tap(0), Some(&address));
        program.may(&phone, &guard, &address, &tap(1)).unwrap();
    }
}
