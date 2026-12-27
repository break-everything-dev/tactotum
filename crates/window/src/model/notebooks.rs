//! The notebooks: how things stand, how they stood before, and what happened when.

use serde::Serialize;
use tactotum_core::memory::JournalEntry;
use tactotum_protocol::{NotebookCard, NotebookVersion};

use super::changes::{Line, changes};
use super::known::Known;
use super::markdown::{Block, blocks};
use super::tasks::sentence;
use super::time::counted;

/// What only this page knows.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Asked {
    /// The notebook that is open. Empty: the first one.
    pub chosen: String,
    /// Its earlier versions, the newest first.
    pub versions: Vec<NotebookVersion>,
    /// The version that is looked at.
    pub version: usize,
    /// What a search in its journal has found, or all of it.
    pub journal: Vec<JournalEntry>,
    pub search: String,
}

/// What the page shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct View {
    pub loaded: bool,
    pub empty: bool,
    pub books: Vec<Book>,
    /// The one that is open.
    pub name: String,
    /// `Used by Language lesson. Changed yesterday at 21:36.`
    pub about: String,
    pub text: String,
    pub page: Vec<Block>,
    pub versions: Vec<Version>,
    pub version: usize,
    /// What was different in the version that is looked at from the one before it.
    pub changes: Vec<Line>,
    /// It is not the present one, so it can be brought back.
    pub former: bool,
    pub journal: Vec<Entry>,
    pub found: String,
}

/// One notebook.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Book {
    pub key: String,
    pub note: String,
}

/// A state of the page at some time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Version {
    pub key: String,
    pub when: String,
    pub by: String,
}

/// What happened in one run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub key: String,
    pub when: String,
    pub text: String,
    pub run: String,
}

/// Which notebook is open.
pub fn open<'known>(known: &'known Known, chosen: &str) -> Option<&'known NotebookCard> {
    let books = known.notebooks.as_deref().unwrap_or_default();
    books.iter().find(|card| card.notebook.name == chosen).or_else(|| books.first())
}

/// The page.
pub fn view(known: &Known, asked: &Asked) -> View {
    let books = known.notebooks.as_deref().unwrap_or_default();
    let card = open(known, &asked.chosen);
    let text = card.map(|card| card.notebook.text.clone()).unwrap_or_default();
    let version = asked.version.min(asked.versions.len().saturating_sub(1));
    let shown = asked.versions.get(version);
    let before = asked.versions.get(version + 1);
    View {
        loaded: known.notebooks.is_some(),
        empty: known.notebooks.is_some() && books.is_empty(),
        books: books
            .iter()
            .map(|card| Book { key: card.notebook.name.clone(), note: users(card, known) })
            .collect(),
        name: card.map(|card| card.notebook.name.clone()).unwrap_or_default(),
        about: card.map(|card| about(card, known)).unwrap_or_default(),
        page: blocks(&text),
        former: shown.is_some_and(|shown| shown.text != text),
        text,
        versions: asked.versions.iter().enumerate().map(|(place, one)| state(place, one, known)).collect(),
        version,
        changes: shown
            .map(|shown| changes(before.map_or("", |before| &before.text), &shown.text))
            .unwrap_or_default(),
        journal: asked.journal.iter().map(|entry| told(entry, known)).collect(),
        found: match (asked.search.trim(), asked.journal.len()) {
            ("", _) => String::new(),
            (search, 0) => format!("Nothing in the journal is about “{search}”."),
            (_, count) => format!("{} found", counted(count, "entry", "entries")),
        },
    }
}

fn users(card: &NotebookCard, known: &Known) -> String {
    let titles: Vec<_> =
        card.tasks.iter().filter_map(|id| known.task(&id.0)).map(|card| card.task.title.clone()).collect();
    match titles.as_slice() {
        [] => "No task uses it".into(),
        [one] => one.clone(),
        many => counted(many.len(), "task", "tasks"),
    }
}

fn about(card: &NotebookCard, known: &Known) -> String {
    let users = match card.tasks.len() {
        0 => "No task uses it.".into(),
        _ => format!("Used by {}.", users(card, known)),
    };
    match card.changed {
        Some(changed) => format!("{users} Last written {}.", known.now.when(changed)),
        None => users,
    }
}

fn state(place: usize, version: &NotebookVersion, known: &Known) -> Version {
    Version {
        key: format!("{place} {}", version.at),
        when: sentence(&known.now.when(version.at)),
        by: if version.run.is_some() { "After a run" } else { "By you" }.into(),
    }
}

fn told(entry: &JournalEntry, known: &Known) -> Entry {
    Entry {
        key: entry.run.0.clone(),
        when: sentence(&known.now.when(entry.at)),
        text: entry.text.clone(),
        run: entry.run.0.clone(),
    }
}
