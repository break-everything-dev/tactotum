//! A model that says what it was told to say.

use std::{
    collections::VecDeque,
    sync::{Mutex, PoisonError},
    time::Duration,
};

use async_trait::async_trait;
use serde_json::Value;
use tactotum_core::ports::{Abilities, Answer, Model, ModelError, Part, Question};

type Mind = Box<dyn Fn(&Question) -> Option<Value> + Send + Sync>;

/// A model with a script: a list of answers, or a rule that makes them.
///
/// In an answer, `{"on": "Living room"}` stands for the number of the first line of the question that contains
/// this text, so that scripts need not know how things are numbered.
pub struct ScriptedModel {
    name: String,
    answers: Mutex<VecDeque<Value>>,
    mind: Option<Mind>,
    abilities: Abilities,
    takes: Duration,
    asked: Mutex<Vec<Question>>,
}

impl ScriptedModel {
    /// Gives these answers one after another, then fails.
    pub fn list(answers: impl IntoIterator<Item = Value>) -> Self {
        Self {
            name: "a script".into(),
            answers: Mutex::new(answers.into_iter().collect()),
            mind: None,
            abilities: Abilities::default(),
            takes: Duration::from_millis(800),
            asked: Mutex::default(),
        }
    }

    /// Makes its answers up. `None` is an answer that makes no sense.
    pub fn rule(mind: impl Fn(&Question) -> Option<Value> + Send + Sync + 'static) -> Self {
        Self { mind: Some(Box::new(mind)), ..Self::list([]) }
    }

    /// It can do this.
    pub const fn can(mut self, abilities: Abilities) -> Self {
        self.abilities = abilities;
        self
    }

    /// It takes so long for an answer.
    pub const fn takes(mut self, time: Duration) -> Self {
        self.takes = time;
        self
    }

    /// Everything that it was asked.
    pub fn asked(&self) -> Vec<Question> {
        self.asked.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// How many answers have not been used.
    pub fn left(&self) -> usize {
        self.answers.lock().unwrap_or_else(PoisonError::into_inner).len()
    }
}

/// All words of a question.
pub fn words(question: &Question) -> String {
    let parts = question.messages.iter().flat_map(|message| &message.parts);
    let texts = parts.filter_map(|part| if let Part::Text(text) = part { Some(text.as_str()) } else { None });
    texts.collect::<Vec<_>>().join("\n")
}

/// The number at the beginning of the last line that contains the text.
fn number_of(text: &str, words: &str) -> Option<u64> {
    words.lines().rev().filter(|line| line.contains(text)).find_map(|line| {
        let digits: String =
            line.trim_start().strip_prefix('[')?.chars().take_while(char::is_ascii_digit).collect();
        digits.parse().ok()
    })
}

fn put_numbers(value: &mut Value, words: &str) {
    match value {
        Value::Object(fields) => {
            for (name, field) in fields {
                if name == "on"
                    && let Value::String(text) = field
                {
                    // A thing that is not there gets a number that is not there either.
                    *field = number_of(text, words).unwrap_or(9999).into();
                }
                put_numbers(field, words);
            }
        }
        Value::Array(values) => values.iter_mut().for_each(|value| put_numbers(value, words)),
        _ => {}
    }
}

#[async_trait]
impl Model for ScriptedModel {
    fn name(&self) -> String {
        self.name.clone()
    }

    fn abilities(&self) -> Abilities {
        self.abilities
    }

    async fn warm_up(&self) -> Result<(), ModelError> {
        Ok(())
    }

    async fn ask(&self, question: &Question) -> Result<Answer, ModelError> {
        self.asked.lock().unwrap_or_else(PoisonError::into_inner).push(question.clone());
        tokio::time::sleep(self.takes).await;
        let value = match &self.mind {
            Some(mind) => mind(question),
            None => self.answers.lock().unwrap_or_else(PoisonError::into_inner).pop_front(),
        };
        let mut value =
            value.ok_or_else(|| ModelError::Nonsense("the script has no answer to this".into()))?;
        let words = words(question);
        put_numbers(&mut value, &words);
        Ok(Answer {
            tokens_read: (words.len() / 4) as u64,
            tokens_written: (value.to_string().len() / 4) as u64,
            tokens_remembered: 0,
            value,
        })
    }
}
