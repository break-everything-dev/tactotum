//! What all services have in common: making sense of an answer, and asking again if there is none in it.

use async_trait::async_trait;
use serde_json::Value;
use tactotum_core::ports::{Abilities, Answer, Model, ModelError, Question};

use crate::{Dialect, Said, lenient, schema};

/// A model of a service, spoken to in its dialect.
pub struct Speaker<D> {
    model: String,
    dialect: D,
}

impl<D: Dialect> Speaker<D> {
    /// The model of this name.
    pub const fn new(model: String, dialect: D) -> Self {
        Self { model, dialect }
    }
}

/// The answer in the form that was asked for, or what is wrong with it.
fn understand(said: &Said, question: &Question) -> Result<Value, String> {
    let mut value = lenient::read(&said.text).ok_or_else(|| {
        let why =
            if said.cut_short { "It was too long and has been cut off" } else { "There was no JSON in it" };
        why.to_owned()
    })?;
    schema::fit(&mut value, &question.schema)?;
    Ok(value)
}

#[async_trait]
impl<D: Dialect> Model for Speaker<D> {
    fn name(&self) -> String {
        format!("{} on {}", self.model, self.dialect.who())
    }

    fn abilities(&self) -> Abilities {
        self.dialect.abilities()
    }

    async fn warm_up(&self) -> Result<(), ModelError> {
        self.dialect.warm_up().await
    }

    async fn ask(&self, question: &Question) -> Result<Answer, ModelError> {
        let mut answer = Answer::default();
        let mut reminder: Option<String> = None;
        loop {
            let said = self.dialect.ask(question, reminder.as_deref()).await?;
            answer.tokens_read += said.tokens_read;
            answer.tokens_remembered += said.tokens_remembered;
            answer.tokens_written += said.tokens_written;
            match understand(&said, question) {
                Ok(value) => {
                    answer.value = value;
                    return Ok(answer);
                }
                Err(why) if reminder.is_none() => {
                    tracing::debug!(model = self.model, why, "asking again");
                    reminder = Some(why);
                }
                // What the model has written is not repeated here: it may quote the screen.
                Err(why) => return Err(ModelError::Nonsense(why)),
            }
        }
    }

    async fn embed(&self, texts: &[String]) -> Option<Result<Vec<Vec<f32>>, ModelError>> {
        self.dialect.embed(texts).await
    }
}

/// What to say to a model whose last answer made no sense.
pub fn remind(why: &str) -> String {
    format!("Your last answer could not be used: {why}. Answer again, with one JSON object and nothing else.")
}

/// What to say to a model whose service cannot hold it to a schema.
pub fn spell_out(schema: &Value) -> String {
    format!("\n\nAnswer with one JSON object that follows this JSON schema, and with nothing else:\n{schema}")
}

/// Numbers out of an answer.
pub fn vectors(values: Option<&Vec<Value>>) -> Vec<Vec<f32>> {
    let vector = |value: &Value| {
        value
            .as_array()
            .map(|numbers| numbers.iter().filter_map(Value::as_f64).map(|number| number as f32).collect())
    };
    values.into_iter().flatten().filter_map(vector).collect()
}
