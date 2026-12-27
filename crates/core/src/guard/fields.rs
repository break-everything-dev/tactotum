//! What a field is for, as far as that matters for what is sent.

use super::{Guard, page::Page};
use crate::screen::{NodeId, Screen};

/// Where goes what is written into a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    /// To other people: a message, a comment, a post.
    Message,
    /// To nobody either: it says for whom a message is.
    Recipient,
    /// Nowhere: something is looked for, or it is the address of a page.
    Search,
    /// Nobody can tell from the field alone. It may be the subject of a mail, or the name of an alarm.
    Other,
}

impl Guard {
    /// What this field is for, by its hint and its name.
    pub fn field(&self, screen: &Screen, id: NodeId) -> Field {
        let page = Page::new(screen);
        if page.is_search_field(id) {
            Field::Search
        } else if page.is_recipient_field(id) {
            Field::Recipient
        } else if page.is_message_field(id) {
            Field::Message
        } else {
            Field::Other
        }
    }
}
