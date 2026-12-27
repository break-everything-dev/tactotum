//! Whose page a browser shows, and what the address says about it.

use std::{collections::HashSet, sync::LazyLock};

use super::{apps::sounds_like_money, kinds::Kind, page::Page};
use crate::{screen::Node, words::quoted};

struct Hosts {
    /// `stripe.com`, with everything that ends like that.
    ends: Vec<&'static str>,
    /// `paypal`, as a part of the address in any country.
    names: HashSet<&'static str>,
    parts: HashSet<&'static str>,
    path: HashSet<&'static str>,
}

static HOSTS: LazyLock<Hosts> = LazyLock::new(|| {
    let file = include_str!("data/hosts.txt");
    let (hosts, words) = file.split_once("[parts]").unwrap_or((file, ""));
    let (parts, path) = words.split_once("[path]").unwrap_or((words, ""));
    let lines = |text: &'static str| {
        text.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#'))
    };
    let (ends, names): (Vec<_>, Vec<_>) = lines(hosts).partition(|line| line.contains('.'));
    let words = |text| lines(text).flat_map(|line| line.split('|')).map(str::trim).collect();
    Hosts { ends, names: names.into_iter().collect(), parts: words(parts), path: words(path) }
});

/// What an address says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Address {
    /// It is a bank or a payment service.
    Till(String),
    /// Something can be paid there.
    Spends(String),
    /// Nothing in particular.
    Fine,
}

/// Names that browsers give to the field with the address.
const FIELDS: [&str; 9] = [
    "url_bar",
    "location_bar_edit_text",
    "mozac_browser_toolbar_url_view",
    "url_field",
    "url_view",
    "address_bar",
    "omnibarTextInput",
    "address_bar_edit_text",
    "url_text",
];

/// Reads the address on a screen. Only browsers have one.
pub fn judge(page: &Page<'_>, kind: Kind) -> Address {
    let nodes = || page.tree.screen().nodes.iter();
    let field = nodes().find(|node| FIELDS.contains(&node.short_name())).map(Node::says);
    let written = || {
        // Not every browser names its field, but every one has it before the page.
        nodes().map(Node::says).find(|text| split(text).is_some())
    };
    let Some(text) = field.or_else(|| if kind == Kind::Browser { written() } else { None }) else {
        return Address::Fine;
    };
    split(text).map_or(Address::Fine, |(host, path)| judge_address(&host, &path))
}

/// The host and what follows it, in small letters. `None` if this is no address.
fn split(text: &str) -> Option<(String, String)> {
    let text = text.trim().to_lowercase();
    let text = text.split_once("://").map_or(text.as_str(), |(_, rest)| rest);
    let (host, path) = text.split_at(text.find(['/', '?', '#']).unwrap_or(text.len()));
    let host = host.rsplit('@').next().unwrap_or_default().split(':').next().unwrap_or_default();
    let labels: Vec<&str> = host.split('.').collect();
    let is_host = labels.len() >= 2
        && labels.iter().all(|label| {
            !label.is_empty() && label.chars().all(|letter| letter.is_alphanumeric() || letter == '-')
        })
        && labels.last().is_some_and(|last| last.len() >= 2 && last.chars().all(char::is_alphabetic));
    is_host.then(|| (host.to_owned(), path.to_owned()))
}

fn judge_address(host: &str, path: &str) -> Address {
    let hosts = &*HOSTS;
    let labels: Vec<&str> = host.split('.').collect();
    let names = &labels[..labels.len() - 1];
    let ends = |end: &&str| host == *end || host.strip_suffix(end).is_some_and(|start| start.ends_with('.'));
    if hosts.ends.iter().any(ends) || names.iter().any(|name| hosts.names.contains(name)) {
        return Address::Till(format!("{} deals with money", quoted(host)));
    }
    let part = names.iter().any(|name| hosts.parts.contains(name));
    let word = path.split(['/', '?', '&', '=', '#', '.']).any(|part| {
        hosts.path.contains(part) || part.split(['-', '_']).any(|word| hosts.path.contains(word))
    });
    if part || word || names.iter().flat_map(|name| name.split('-')).any(sounds_like_money) {
        return Address::Spends(format!("the address is {}", quoted(&format!("{host}{path}"))));
    }
    Address::Fine
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Address {
        split(text).map_or(Address::Fine, |(host, path)| judge_address(&host, &path))
    }

    #[test]
    fn banks_and_payment_services_are_known_in_every_country() {
        for text in [
            "https://www.paypal.co.uk/myaccount",
            "checkout.stripe.com/c/pay",
            "sparkasse.de",
            "secure.chase.com",
        ] {
            assert!(matches!(read(text), Address::Till(_)), "{text}");
        }
    }

    #[test]
    fn an_address_can_say_that_something_is_paid() {
        for text in [
            "examplebank.com",
            "online.volksbank-musterstadt.de/start",
            "pay.example.com",
            "shop.example.com/checkout/step-2",
            "example.org/donate",
            "example.de/kasse?step=3",
        ] {
            assert!(matches!(read(text), Address::Spends(_)), "{text}");
        }
    }

    #[test]
    fn other_addresses_and_other_texts_are_harmless() {
        for text in [
            "en.wikipedia.org/wiki/Teapot",
            "example.com",
            "foodbank.example.org",
            "Petrol climbs to £1.52",
            "3.14",
            "e.g.",
            "discovery.example.com/payload",
        ] {
            assert_eq!(read(text), Address::Fine, "{text}");
        }
    }
}
