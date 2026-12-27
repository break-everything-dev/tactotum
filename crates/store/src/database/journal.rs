//! What happened in each run, and finding it again.
//!
//! The search is by words and, if there are vectors, by meaning. Both give an order, and an entry is the better the
//! nearer it is to the top in either of them (reciprocal rank fusion). A task fills a few hundred entries a year, so
//! comparing with all of them is quicker than any index.

use std::collections::HashMap;

use jiff::Timestamp;
use rusqlite::{Row, params};
use tactotum_core::memory::JournalEntry;
use tactotum_core::run::RunId;

use super::{Database, millis, timestamp};
use crate::StoreError;

/// Entries that are not among the first so many of an order have no say.
const LOOKED_AT: u32 = 50;
/// The usual constant of reciprocal rank fusion: how little it matters whether something is first or third.
const SMOOTHING: f64 = 60.0;

/// An entry for the journal.
#[derive(Debug, Clone, PartialEq)]
pub struct NewEntry {
    /// The name of the notebook that it belongs to.
    pub notebook: String,
    /// What happened.
    pub entry: JournalEntry,
    /// Its meaning, and the model that has worked it out.
    pub vector: Option<(String, Vec<f32>)>,
}

impl Database {
    /// Adds an entry.
    pub fn add_entry(&self, new: &NewEntry) -> Result<(), StoreError> {
        let (model, vector) = new.vector.as_ref().map(|(model, vector)| (model, to_bytes(vector))).unzip();
        self.lock().execute(
            "INSERT INTO journal (notebook, run, at, text, vector, model) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![new.notebook, new.entry.run.0, millis(new.entry.at), new.entry.text, vector, model],
        )?;
        Ok(())
    }

    /// The newest entries, the newest first.
    pub fn last_entries(&self, notebook: &str, limit: u32) -> Result<Vec<JournalEntry>, StoreError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(
            "SELECT run, at, text FROM journal WHERE notebook = ?1 ORDER BY id DESC LIMIT ?2",
        )?;
        let rows = query.query_map(params![notebook, limit], read_entry)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// How many entries there are, and when the last one was written.
    pub fn count_entries(&self, notebook: &str) -> Result<(u32, Option<Timestamp>), StoreError> {
        let sql = "SELECT count(*), max(at) FROM journal WHERE notebook = ?1";
        Ok(self.lock().query_row(sql, [notebook], |row| {
            Ok((row.get(0)?, row.get::<_, Option<i64>>(1)?.map(timestamp)))
        })?)
    }

    /// The entries that fit best, the best first. `meaning` is the vector of the search and the model that has made
    /// it; entries with vectors of other models are only found by their words.
    pub fn search_journal(
        &self,
        notebook: &str,
        words: &str,
        meaning: Option<(&str, &[f32])>,
        limit: u32,
    ) -> Result<Vec<JournalEntry>, StoreError> {
        let mut orders = vec![self.by_words(notebook, words)?];
        if let Some((model, vector)) = meaning {
            orders.push(self.by_meaning(notebook, model, vector)?);
        }
        let mut scores: HashMap<i64, f64> = HashMap::new();
        for order in orders {
            for (rank, id) in order.into_iter().enumerate() {
                *scores.entry(id).or_default() += 1.0 / (SMOOTHING + rank as f64);
            }
        }
        let mut best: Vec<(i64, f64)> = scores.into_iter().collect();
        // The newer one first if they are equally good.
        best.sort_by(|one, other| other.1.total_cmp(&one.1).then(other.0.cmp(&one.0)));
        best.truncate(limit as usize);
        let connection = self.lock();
        let mut query = connection.prepare_cached("SELECT run, at, text FROM journal WHERE id = ?1")?;
        let entries = best.into_iter().map(|(id, _)| query.query_row([id], read_entry));
        Ok(entries.collect::<Result<_, _>>()?)
    }

    fn by_words(&self, notebook: &str, words: &str) -> Result<Vec<i64>, StoreError> {
        // Each word in quotes, so that nothing in it is taken for a command of the search. Any of them will do.
        let words: Vec<String> = words
            .split(|letter: char| !letter.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .take(32)
            .map(|word| format!("\"{word}\""))
            .collect();
        if words.is_empty() {
            return Ok(Vec::new());
        }
        let connection = self.lock();
        let mut query = connection.prepare_cached(
            "SELECT journal.id FROM journal_words JOIN journal ON journal.id = journal_words.rowid
             WHERE journal_words MATCH ?1 AND journal.notebook = ?2
             ORDER BY bm25(journal_words), journal.id DESC LIMIT ?3",
        )?;
        let ids = query.query_map(params![words.join(" OR "), notebook, LOOKED_AT], |row| row.get(0))?;
        Ok(ids.collect::<Result<_, _>>()?)
    }

    fn by_meaning(&self, notebook: &str, model: &str, wanted: &[f32]) -> Result<Vec<i64>, StoreError> {
        let connection = self.lock();
        let mut query = connection.prepare_cached(
            "SELECT id, vector FROM journal WHERE notebook = ?1 AND model = ?2 AND vector IS NOT NULL",
        )?;
        let rows =
            query.query_map(params![notebook, model], |row| Ok((row.get(0)?, row.get::<_, Vec<u8>>(1)?)))?;
        let mut found: Vec<(i64, f32)> = Vec::new();
        for row in rows {
            let (id, vector) = row?;
            if vector.len() == wanted.len() * 4 {
                found.push((id, likeness(wanted, &vector)));
            }
        }
        found.sort_by(|one, other| other.1.total_cmp(&one.1));
        found.truncate(LOOKED_AT as usize);
        Ok(found.into_iter().map(|(id, _)| id).collect())
    }
}

fn read_entry(row: &Row<'_>) -> rusqlite::Result<JournalEntry> {
    Ok(JournalEntry { run: RunId(row.get(0)?), at: timestamp(row.get(1)?), text: row.get(2)? })
}

fn to_bytes(vector: &[f32]) -> Vec<u8> {
    vector.iter().flat_map(|value| value.to_le_bytes()).collect()
}

/// The cosine of the angle between the two.
fn likeness(one: &[f32], other: &[u8]) -> f32 {
    let (mut product, mut length_one, mut length_other) = (0.0_f32, 0.0_f32, 0.0_f32);
    for (a, b) in one.iter().zip(other.as_chunks::<4>().0) {
        let b = f32::from_le_bytes(*b);
        product += a * b;
        length_one += a * a;
        length_other += b * b;
    }
    let lengths = (length_one * length_other).sqrt();
    if lengths > 0.0 { product / lengths } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fill(database: &Database, entries: &[(&str, &str, Option<[f32; 2]>)]) {
        for (index, (notebook, text, vector)) in entries.iter().enumerate() {
            let entry = JournalEntry {
                run: RunId(format!("{index}")),
                at: timestamp(i64::try_from(index).unwrap() * 1000),
                text: (*text).into(),
            };
            let vector = vector.map(|vector| ("small".to_owned(), vector.to_vec()));
            database.add_entry(&NewEntry { notebook: (*notebook).into(), entry, vector }).unwrap();
        }
    }

    fn texts(entries: Vec<JournalEntry>) -> Vec<String> {
        entries.into_iter().map(|entry| entry.text).collect()
    }

    #[test]
    fn words_are_found_in_any_form_and_only_in_their_own_journal() {
        let database = Database::in_memory().unwrap();
        fill(
            &database,
            &[
                ("game", "Reached level 12 and collected the daily reward.", None),
                ("game", "Lost twice at level 13.", None),
                ("diary", "Collected the post.", None),
            ],
        );
        let found = |words: &str| texts(database.search_journal("game", words, None, 5).unwrap());
        assert_eq!(found("collecting rewards"), ["Reached level 12 and collected the daily reward."]);
        assert_eq!(found("level").len(), 2);
        assert_eq!(found("post"), Vec::<String>::new());
    }

    #[test]
    fn nothing_that_is_searched_for_can_break_the_search() {
        let database = Database::in_memory().unwrap();
        fill(&database, &[("game", "Lost \"twice\" at level 13.", None)]);
        for words in ["\"", "NEAR(", "level* OR", "a:b", "-", "'; DROP TABLE journal", "", "text : \"twice"] {
            database.search_journal("game", words, None, 5).unwrap();
        }
        assert_eq!(database.count_entries("game").unwrap().0, 1);
    }

    #[test]
    fn what_fits_by_words_and_by_meaning_comes_first() {
        let database = Database::in_memory().unwrap();
        fill(
            &database,
            &[
                ("game", "The dragon was too strong.", Some([1.0, 0.0])),
                ("game", "Bought nothing, sold the sword.", Some([0.9, 0.1])),
                ("game", "The sword is with the smith.", Some([0.0, 1.0])),
            ],
        );
        let found = database.search_journal("game", "sword", Some(("small", &[1.0, 0.0])), 3).unwrap();
        assert_eq!(texts(found)[2], "The dragon was too strong.", "it fits in one way only");
        let by_another = database.search_journal("game", "xyz", Some(("large", &[1.0, 0.0])), 2).unwrap();
        assert_eq!(by_another, [], "vectors of different models cannot be compared");
    }

    #[test]
    fn a_deleted_journal_is_not_found_any_more() {
        let database = Database::in_memory().unwrap();
        fill(&database, &[("game", "Reached level 12.", None), ("other", "Reached level 1.", None)]);
        database.delete_notebook("game").unwrap();
        assert_eq!(database.search_journal("game", "level", None, 5).unwrap(), []);
        assert_eq!(database.search_journal("other", "level", None, 5).unwrap().len(), 1);
    }
}
