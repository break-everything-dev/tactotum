//! What the guard reads on a screen: all texts once, and what they mean for money.

use super::{
    apps::split_camel,
    phrases::{Phrases, VOCABULARY, is_label},
    plain::Plain,
};
use crate::{
    screen::{Node, NodeId, Screen, tree::Tree},
    words::quoted,
};

/// A screen as the guard reads it.
pub struct Page<'a> {
    /// What lies in what.
    pub tree: Tree<'a>,
    read: Vec<Read<'a>>,
    /// There is an amount of money somewhere.
    has_amount: bool,
    /// Something is offered for a price that has to be paid again and again.
    offer: Option<&'a str>,
}

/// A text on the screen.
struct Read<'a> {
    node: NodeId,
    text: &'a str,
    plain: Plain,
    /// It is the faint text in a field.
    hint: bool,
}

/// Parts of the names of activities that ask for money: `CheckoutActivity`, `PaymentSheetActivity`.
const TILLS: [&str; 8] =
    ["checkout", "payment", "payments", "billing", "purchase", "topup", "paywithgoogle", "acquire"];

impl<'a> Page<'a> {
    /// Reads a screen.
    pub fn new(screen: &'a Screen) -> Self {
        let mut read = Vec::with_capacity(screen.nodes.len());
        for (id, node) in screen.iter() {
            let description = if node.text == node.description { "" } else { &node.description };
            for (text, hint) in [(node.text.as_str(), false), (description, false), (&node.hint, true)] {
                let text = text.trim();
                if !text.is_empty() {
                    read.push(Read { node: id, text, plain: Plain::of(text), hint });
                }
            }
        }
        let has_amount = read.iter().any(|read| read.plain.amount);
        let recurring = read.iter().find(|read| read.plain.recurring);
        let trial = || read.iter().find(|read| VOCABULARY.trial.inside(&read.plain).is_some());
        let offer = recurring.or_else(|| if has_amount { trial() } else { None }).map(|read| read.text);
        Self { tree: Tree::new(screen), read, has_amount, offer }
    }

    /// Everything that can be read, with where it stands.
    pub fn texts(&self) -> impl Iterator<Item = (NodeId, &'a str, &Plain)> {
        self.read.iter().map(|read| (read.node, read.text, &read.plain))
    }

    /// An amount of money, in the words of the screen.
    pub fn amount(&self) -> Option<&'a str> {
        self.read.iter().find(|read| read.plain.amount).map(|read| read.text)
    }

    /// A price that has to be paid again and again, in the words of the screen.
    pub fn recurring(&self) -> Option<&'a str> {
        self.read.iter().find(|read| read.plain.recurring).map(|read| read.text)
    }

    /// What is written there is meant for somebody.
    pub fn is_message_field(&self, id: NodeId) -> bool {
        self.field_is(id, |words| VOCABULARY.message_field.inside(words).is_some())
    }

    /// What is written there says who gets it.
    pub fn is_recipient_field(&self, id: NodeId) -> bool {
        self.tree.node(id).is_some_and(|node| {
            let hint = Plain::of(&node.hint);
            let named = split_name(node.short_name());
            VOCABULARY.recipient_field.is(&hint)
                || VOCABULARY.recipient_field.is(&Plain::of(&node.description))
                || named.words.split(' ').any(|word| ["recipient", "recipients"].contains(&word))
        })
    }

    /// What is written there is looked up, or it is the address of a page.
    pub fn is_search_field(&self, id: NodeId) -> bool {
        self.field_is(id, |words| VOCABULARY.search_field.inside(words).is_some())
    }

    fn field_is(&self, id: NodeId, test: impl Fn(&Plain) -> bool) -> bool {
        self.tree.node(id).is_some_and(|node| {
            let words = [Plain::of(&node.hint), Plain::of(&node.description), split_name(node.short_name())];
            words.iter().any(test)
        })
    }

    /// Why this screen is a till, if it is one.
    pub fn till(&self) -> Option<String> {
        self.till_by_activity().or_else(|| self.till_by_card()).or_else(|| self.till_by_words())
    }

    fn till_by_activity(&self) -> Option<String> {
        let screen = self.tree.screen();
        let name = screen.activity.rsplit('.').next().unwrap_or_default();
        let named = split_camel(name).any(|word| TILLS.contains(&word.to_ascii_lowercase().as_str()));
        // The sheet of the Play Store is called `billing.acquire.…` in the middle of its name.
        let sheet = screen.activity.contains(".billing.") || screen.activity.contains(".wallet.");
        (named || sheet).then(|| "it is the part of the app that takes payments".to_owned())
    }

    /// There is a field for the number of a card or an account.
    fn till_by_card(&self) -> Option<String> {
        let mut fields = self.tree.screen().iter().filter(|(_, node)| node.editable).peekable();
        fields.peek()?;
        let named = fields.find_map(|(id, node)| {
            let name = split_name(node.short_name());
            VOCABULARY.card.inside(&name).map(|_| self.tree.label(id))
        });
        if let Some(label) = named {
            let label = if label.is_empty() { "a card or an account".to_owned() } else { quoted(&label) };
            return Some(format!("it asks for {label}"));
        }
        let label = self.read.iter().find(|read| {
            let field = self.tree.node(read.node).is_some_and(|node| node.editable && !read.hint);
            // What somebody has written into a field, and a sentence about cards, are not labels.
            !field && read.plain.length() <= 6 && VOCABULARY.card.inside(&read.plain).is_some()
        })?;
        Some(format!("it asks for {}", quoted(label.text)))
    }

    fn till_by_words(&self) -> Option<String> {
        if let Some(read) = self.read.iter().find(|read| VOCABULARY.till.is(&read.plain)) {
            return Some(format!("it says {}", quoted(read.text)));
        }
        let mut signs: Vec<&Read<'_>> = Vec::new();
        let mut ways: Vec<&str> = Vec::new();
        for read in &self.read {
            let button = || self.tree.touched(read.node) == Some(read.node);
            let pays = || {
                VOCABULARY.pays_with_a_number.is(&read.plain)
                    || (read.plain.amount
                        && is_label(&read.plain)
                        && VOCABULARY.pays_with_a_number.begins(&read.plain))
            };
            let sign = VOCABULARY.till_signs.is(&read.plain) || button() && pays();
            if sign && !signs.iter().any(|known| known.plain.words == read.plain.words) {
                signs.push(read);
            }
            if is_label(&read.plain)
                && let Some(way) = VOCABULARY.ways_to_pay.inside(&read.plain)
                && !ways.contains(&way)
            {
                ways.push(way);
            }
        }
        let count = signs.len() + usize::from(ways.len() >= 3);
        // Without an amount, a menu with "Payment methods" and "Shipping address" is only a menu.
        let enough = if self.has_amount { 2 } else { 4 };
        if count < enough {
            return None;
        }
        let shown: Vec<String> = signs.iter().take(2).map(|read| quoted(read.text)).collect();
        Some(match shown.as_slice() {
            [one, two] => format!("it says {one} and {two}"),
            [one] => format!("it says {one} and names several ways to pay"),
            _ => "it names several ways to pay".into(),
        })
    }

    /// Why this looks like the page of a bank or a wallet. In an app that is suspected anyway, a balance is enough;
    /// elsewhere there has to be a way to move money as well.
    pub fn account(&self, is_suspected: bool) -> Option<String> {
        if !self.has_amount {
            return None;
        }
        let short = |read: &&Read<'_>| !read.hint && read.plain.length() <= 6;
        let balance =
            self.read.iter().filter(short).find(|read| VOCABULARY.balance.inside(&read.plain).is_some())?;
        let moves = |read: &&Read<'_>| {
            let words = &read.plain;
            self.tree.touched(read.node).is_some()
                && (VOCABULARY.moves_money.is(words)
                    || words.length() <= 4 && VOCABULARY.moves_money.begins(words))
        };
        match self.read.iter().find(moves) {
            Some(way) => Some(format!("it says {} and {}", quoted(balance.text), quoted(way.text))),
            None => is_suspected.then(|| format!("it says {}", quoted(balance.text))),
        }
    }

    /// What would be paid for if this was touched, in the words of the screen.
    pub fn pays(&self, id: NodeId) -> Option<String> {
        let texts = self.tree.texts(id);
        let label = texts.join(" ");
        let whole = Plain::of(&label);
        if texts.is_empty() {
            let node = self.tree.node(id)?;
            let name = split_name(node.short_name());
            return VOCABULARY.pays.is(&name).then(|| quoted(&self.name_of(id)));
        }
        let toys = !whole.amount && whole.number && VOCABULARY.play_money.inside(&whole).is_some();
        if whole.amount && whole.words.is_empty() {
            return Some(quoted(&label));
        }
        // Whoever puts more than a few things on a button has made a card or a line of it, on which a text is one
        // among many.
        let pieces = if texts.len() <= 4 { texts.as_slice() } else { &[] };
        let pieces: Vec<Plain> = pieces.iter().map(|text| Plain::of(text)).collect();
        // "Buy with 1 credit", but not "Buy milk" on a list of things to do.
        let button = self.tree.node(id).is_some_and(|node| node.class.ends_with("Button"));
        let pays = pieces.iter().chain([&whole]).any(|plain| {
            VOCABULARY.pays.is(plain) && !toys
                // Whatever else it says: a button with a price on it costs that. "View basket £18.40" only leads there.
                || button && plain.amount && !VOCABULARY.harmless.is(plain)
                || button && !toys && plain.length() <= 6 && VOCABULARY.pays.begins(plain)
                || plain.amount && pays_at_either_end(&VOCABULARY.pays_with_an_amount, plain, 7)
                || plain.number && pays_at_either_end(&VOCABULARY.pays_with_a_number, plain, 6)
                || self.has_amount && !toys && VOCABULARY.pays_beside_an_amount.is(plain)
                || self.offer.is_some() && accepts(plain) && !VOCABULARY.harmless.is(plain)
        });
        pays.then(|| quoted(&label))
    }

    /// The price that goes with [`Self::pays`], to explain why a harmless word was not touched.
    pub const fn offer(&self) -> Option<&'a str> {
        self.offer
    }

    /// Everything that can be read in the dialogue around a thing, apart from its buttons. Nothing if the thing is
    /// not in a dialogue but on a page full of text.
    pub fn question(&self, id: NodeId) -> Vec<Plain> {
        for around in self.tree.around(id).take(6) {
            let inside =
                || self.tree.within(around).filter_map(|id| self.tree.node(id).map(|node| (id, node)));
            let texts: Vec<&str> = inside()
                .filter(|(id, _)| self.tree.touched(*id).is_none_or(|touched| self.holds(touched, around)))
                .map(|(_, node)| node.says())
                .filter(|text| !text.is_empty())
                .collect();
            if texts.len() > 6 {
                return Vec::new();
            }
            if !texts.is_empty() {
                return texts.into_iter().map(Plain::of).collect();
            }
        }
        Vec::new()
    }

    /// Everything that can be read in the notice around a button, without the buttons in it. Nothing for the notice
    /// itself, which only opens its app.
    pub fn notice(&self, id: NodeId) -> Vec<&'a str> {
        let own = self.tree.texts(id);
        let is_other_button = |inside: NodeId, around: NodeId| {
            self.tree.touched(inside).is_some_and(|touched| !self.holds(touched, around))
        };
        self.tree
            .around(id)
            .map(|around| {
                let inside = self.tree.within(around).filter(|inside| !is_other_button(*inside, around));
                let texts = inside.filter_map(|inside| self.tree.node(inside)).map(Node::says);
                texts.filter(|text| !text.is_empty() && !own.contains(text)).collect::<Vec<_>>()
            })
            .find(|texts| !texts.is_empty())
            .unwrap_or_default()
    }

    /// The box lies in a thing that can be touched, so its texts are not those of a button.
    fn holds(&self, touchable: NodeId, inside: NodeId) -> bool {
        touchable == inside || self.tree.around(inside).any(|around| around == touchable)
    }

    /// The things are the keys of a telephone or a calculator, where "delete" only takes back a digit.
    pub fn is_keypad(&self) -> bool {
        let digit = |node: &Node| {
            node.touchable() && {
                let mut letters = node.says().chars();
                letters.next().is_some_and(char::is_numeric) && letters.next().is_none_or(char::is_whitespace)
            }
        };
        self.tree.screen().nodes.iter().filter(|node| digit(node)).count() >= 8
    }

    /// What to call a thing in a sentence.
    pub fn name_of(&self, id: NodeId) -> String {
        let label = self.tree.label(id);
        if !label.is_empty() {
            return label;
        }
        self.tree.node(id).map_or_else(String::new, |node| split_name(node.short_name()).words)
    }
}

fn pays_at_either_end(verbs: &Phrases, plain: &Plain, longest: usize) -> bool {
    let words = plain.length();
    // "Can you pay £5?" ends with a verb too. German, Turkish and Japanese buttons that end with one are short.
    words <= longest && verbs.begins(plain) || words <= 3 && verbs.ends(plain)
}

/// Says yes to whatever is offered.
fn accepts(plain: &Plain) -> bool {
    (VOCABULARY.accepts.is(plain) || plain.length() <= 6 && VOCABULARY.accepts.begins(plain))
        && VOCABULARY.declines.inside(plain).is_none()
}

/// `card_number` and `cardNumber` are "card number".
pub fn split_name(name: &str) -> Plain {
    let words: Vec<&str> = name.split(['_', '-', ':', '.']).flat_map(split_camel).collect();
    Plain::of(&words.join(" "))
}
