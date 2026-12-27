//! Goes through the words of a sentence, clause by clause, and gathers what is said.
//!
//! The order of the clauses does not matter: "at 9 on weekdays until April" and "until April, weekdays at 9" are the
//! same. What a clause leaves open is settled in [`finish`](super::finish), once everything has been read.

use jiff::civil::{Date, DateTime};

use super::clock::Clock;
use super::parts::{MonthDay, Months, Weekdays};
use super::words::{Part, Token, Unit, Word};
use super::{Misunderstood, Schedule, Understood};

/// Why reading ended early.
pub(super) enum Stop {
    /// It makes no sense, and nothing will help.
    Wrong(Misunderstood),
    /// A second time or a second kind of day has come up, so there may be two schedules in one sentence.
    Mixed,
}

impl From<Misunderstood> for Stop {
    fn from(wrong: Misunderstood) -> Self {
        Self::Wrong(wrong)
    }
}

/// Whether there was such a clause here.
pub(super) type Step = Result<bool, Stop>;

/// A date as it was said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Said {
    /// With its year, or one that can be counted from today.
    Exact(Date),
    /// Without a year: month and day.
    Yearless(i8, i8),
}

/// What has been said so far.
#[derive(Debug, Clone, Default)]
pub(super) struct Draft {
    /// "Every" or something like it was said.
    pub repeats: bool,
    /// "Today" was said.
    pub today: bool,
    /// Every so many units.
    pub rhythm: Option<(u32, Unit)>,
    pub weekdays: Weekdays,
    pub except: Weekdays,
    pub month_days: Vec<MonthDay>,
    pub months: Option<Months>,
    pub dates: Vec<Said>,
    pub times: Vec<Clock>,
    pub part: Option<Part>,
    /// Every so many minutes.
    pub interval: Option<u32>,
    pub window: Option<(Option<Clock>, Option<Clock>)>,
    pub from: Option<Date>,
    pub until: Option<Date>,
    /// "For the next 5 days".
    pub length: Option<(u32, Unit)>,
    /// "Three times a day", or a week, or a month.
    pub count: Option<(u32, Unit)>,
    /// "In 20 minutes".
    pub moment: Option<DateTime>,
    pub notes: Vec<String>,
}

impl Draft {
    /// Something was said about days, beyond a rhythm that needs more.
    pub(super) fn has_days(&self) -> bool {
        !self.weekdays.is_empty()
            || !self.month_days.is_empty()
            || !self.dates.is_empty()
            || self.moment.is_some()
            || matches!(self.rhythm, Some((_, Unit::Day)))
    }

    /// Something was said about the time of day.
    pub(super) fn has_times(&self) -> bool {
        !self.times.is_empty() || self.interval.is_some()
    }
}

pub(super) struct Reader<'a> {
    pub tokens: &'a [Token],
    pub at: usize,
    pub now: DateTime,
    pub draft: Draft,
}

/// Reads a whole sentence.
pub(super) fn read(tokens: &[Token], now: DateTime) -> Result<Understood, Misunderstood> {
    let mut drafts = Vec::new();
    for sentence in tokens.split(|token| token.word == Word::Semicolon) {
        if !sentence.is_empty() {
            drafts.extend(several(sentence, now)?);
        }
    }
    if drafts.is_empty() {
        return Err(Misunderstood::new(
            "Nothing was said about when.",
            "Say it like “every weekday at 7:30”.",
        ));
    }
    let mut rules = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    for mut draft in drafts {
        rules.extend(draft.finish(now)?);
        for note in draft.notes {
            if !notes.contains(&note) {
                notes.push(note);
            }
        }
    }
    let mistakes = tokens.iter().filter_map(|token| {
        let name = token.instead_of?;
        Some(format!("“{}” was read as “{name}”.", crate::text::plain(&token.written, 40)))
    });
    let notes = mistakes.chain(notes).collect();
    Ok(Understood { schedule: Schedule::new(rules), notes })
}

/// Reads one schedule, or several that are joined by "and".
fn several(tokens: &[Token], now: DateTime) -> Result<Vec<Draft>, Misunderstood> {
    match one(tokens, now) {
        Ok(draft) => Ok(vec![draft]),
        Err(Stop::Wrong(wrong)) => Err(wrong),
        Err(Stop::Mixed) => apart(tokens, now).ok_or_else(|| {
            Misunderstood::new(
                "It is not clear which time belongs to which day.",
                "Separate them with a semicolon: “weekdays at 7:30; weekends at 9”.",
            )
        }),
    }
}

/// Finds a place where the sentence can be cut into two that both make sense alone.
fn apart(tokens: &[Token], now: DateTime) -> Option<Vec<Draft>> {
    let whole = |tokens| one(tokens, now).ok().filter(|draft| draft.has_days() && draft.has_times());
    let joins = |token: &Token| matches!(token.word, Word::And | Word::Comma);
    for (index, _) in tokens.iter().enumerate().filter(|(_, token)| joins(token)) {
        let Some(first) = whole(&tokens[..index]) else { continue };
        let after = tokens[index..].iter().take_while(|token| joins(token)).count();
        let rest = &tokens[index + after..];
        let rest = whole(rest).map(|draft| vec![draft]).or_else(|| apart(rest, now));
        if let Some(mut rest) = rest {
            rest.insert(0, first);
            share_the_end(&mut rest);
            return Some(rest);
        }
    }
    None
}

/// "Weekdays at 7 and weekends at 9 until April" ends altogether in April.
fn share_the_end(drafts: &mut [Draft]) {
    let Some((last, others)) = drafts.split_last_mut() else { return };
    let bounded = |draft: &Draft| draft.from.is_some() || draft.until.is_some() || draft.length.is_some();
    if bounded(last) && !others.iter().any(bounded) {
        for other in others {
            (other.from, other.until, other.length) = (last.from, last.until, last.length);
        }
    }
}

/// Reads one schedule.
fn one(tokens: &[Token], now: DateTime) -> Result<Draft, Stop> {
    let mut reader = Reader { tokens, at: 0, now, draft: Draft::default() };
    let joins =
        |token: &Token| matches!(token.word, Word::And | Word::Or | Word::On | Word::At | Word::Every);
    if let Some(last) = tokens.last().filter(|token| joins(token)) {
        let what = format!("Something is missing after “{}”.", crate::text::plain(&last.written, 40));
        return Err(Misunderstood::new(what, "Say it like “every weekday at 7:30”.").into());
    }
    while reader.at < tokens.len() {
        let before = reader.at;
        let applied = reader.relative()?
            || reader.interval()?
            || reader.count()?
            || reader.bound()?
            || reader.window()?
            || reader.day()?
            || reader.time()?
            || reader.filler();
        if !applied || reader.at == before {
            return Err(reader.unclear().into());
        }
    }
    Ok(reader.draft)
}

impl Reader<'_> {
    /// The word that is so many further on.
    pub fn peek(&self, ahead: usize) -> Option<Word> {
        self.tokens.get(self.at + ahead).map(|token| token.word)
    }

    /// Takes the next word if it is that one.
    pub fn eat(&mut self, word: Word) -> bool {
        let is = self.peek(0) == Some(word);
        self.at += usize::from(is);
        is
    }

    /// Takes words that say nothing here.
    pub fn skip(&mut self, words: &[Word]) {
        while self.peek(0).is_some_and(|word| words.contains(&word)) {
            self.at += 1;
        }
    }

    /// Takes the next word if it means something, and says what.
    pub fn take<T>(&mut self, meaning: impl FnOnce(Word) -> Option<T>) -> Option<T> {
        let found = self.peek(0).and_then(meaning);
        self.at += usize::from(found.is_some());
        found
    }

    /// Tries something, and goes back if it comes to nothing.
    pub fn attempt<T>(&mut self, what: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        let before = self.at;
        let found = what(self);
        if found.is_none() {
            self.at = before;
        }
        found
    }

    /// Goes over what joins the parts of a list: a comma, "and", or both.
    pub fn joined(&mut self) -> bool {
        let before = self.at;
        self.skip(&[Word::Comma, Word::And]);
        self.at > before
    }

    pub fn note(&mut self, note: impl Into<String>) {
        self.draft.notes.push(note.into());
    }

    fn filler(&mut self) -> bool {
        const FILLERS: &[Word] =
            &[Word::Comma, Word::And, Word::The, Word::On, Word::In, Word::Nothing, Word::Dash];
        self.peek(0).is_some_and(|word| FILLERS.contains(&word)) && {
            self.at += 1;
            true
        }
    }

    /// Nothing fits what comes here.
    pub fn unclear(&self) -> Misunderstood {
        let rest: Vec<&str> =
            self.tokens[self.at..].iter().take(4).map(|token| token.written.as_str()).collect();
        if self.peek(0) == Some(Word::Or) {
            return Misunderstood::new(
                "“or” leaves open which one is meant.",
                "Say “and” for both, or name just one.",
            );
        }
        if self.peek(0) == Some(Word::Now) {
            return Misunderstood::hopeless(
                "A schedule is for later.",
                "Leave it empty and start the task by hand, or say “in 10 minutes”.",
            );
        }
        Misunderstood::new(
            format!("It is not clear what “{}” means here.", crate::text::plain(&rest.join(" "), 60)),
            "Say it like “every weekday at 7:30” or “on the 1st and 15th at 9”.",
        )
    }
}
