//! Ollama, in its own language. Through the one it shares with others it would forget the model after five
//! minutes, think aloud, and read only the first part of a long question.

use std::{
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

use async_trait::async_trait;
use base64::{Engine, prelude::BASE64_STANDARD};
use serde_json::{Value, json};
use tactotum_core::ports::{Abilities, ModelError, Part, Question, Speaker as Who};

use crate::{
    Dialect, Said, family,
    http::{Line, Trouble},
    manners::{Manners, Wish},
    speaker::{remind, vectors},
};

/// A large model takes a while to be read from the disk.
const PATIENCE_TO_LOAD: Duration = Duration::from_mins(5);
const PATIENCE: Duration = Duration::from_mins(3);
/// Between two tasks of an evening the model should stay where it is.
const KEEP: &str = "30m";
/// How much of a question is read, in tokens. A change makes Ollama load the model anew, so there are only a few
/// steps and none back.
const ROOMS: [u32; 4] = [8_192, 16_384, 32_768, 65_536];

const FORMAT: usize = 0;
const THINK: usize = 1;
const WISHES: &[Wish] = &[
    // The schema, then just "json".
    Wish { names: &["format", "grammar", "schema"], ways: 2 },
    // Not at all, then a little: some models cannot be stopped from thinking.
    Wish { names: &["think"], ways: 2 },
];

/// A model in Ollama.
pub struct Ollama {
    line: Line,
    model: String,
    abilities: Mutex<Abilities>,
    manners: Manners,
    room: AtomicU32,
    only_this_computer: bool,
}

impl Ollama {
    /// Nothing is asked yet.
    pub fn new(line: Line, model: String, only_this_computer: bool) -> Self {
        let abilities = Mutex::new(family::guess(&model));
        // It always thinks, but it can be told how much.
        let think = u8::from(model.contains("gpt-oss"));
        let manners = Manners::new(WISHES, &[0, think]);
        let room = AtomicU32::new(ROOMS[0]);
        Self { line, model, abilities, manners, room, only_this_computer }
    }

    fn body(&self, question: &Question, reminder: Option<&str>, ways: &[u8]) -> Value {
        let mut messages = vec![json!({ "role": "system", "content": question.instructions })];
        let mut length = question.instructions.len();
        for message in &question.messages {
            let texts = message.parts.iter().filter_map(|part| match part {
                Part::Text(text) => Some(text.as_str()),
                Part::Picture(_) => None,
            });
            let text = texts.collect::<Vec<_>>().join("\n\n");
            let pictures = message.parts.iter().filter_map(|part| match part {
                Part::Picture(picture) => Some(BASE64_STANDARD.encode(&picture.bytes)),
                Part::Text(_) => None,
            });
            let pictures: Vec<String> = pictures.collect();
            // A picture takes about as much room as six thousand letters.
            length += text.len() + pictures.len() * 6_000;
            let role = if message.speaker == Who::User { "user" } else { "assistant" };
            messages.push(if pictures.is_empty() {
                json!({ "role": role, "content": text })
            } else {
                json!({ "role": role, "content": text, "images": pictures })
            });
        }
        if let Some(why) = reminder {
            messages.push(json!({ "role": "user", "content": remind(why) }));
        }
        let format = match ways[FORMAT] {
            0 => question.schema.clone(),
            1 => json!("json"),
            _ => Value::Null,
        };
        let mut body = json!({
            "model": self.model,
            "messages": messages,
            "stream": false,
            "keep_alive": KEEP,
            "options": {
                "temperature": if reminder.is_some() { 0.4 } else { 0.0 },
                "num_predict": question.longest_answer,
                "num_ctx": self.room_for(length, question.longest_answer),
            },
        });
        if !format.is_null() {
            body["format"] = format;
        }
        match ways[THINK] {
            0 => body["think"] = json!(false),
            1 => body["think"] = json!("low"),
            _ => {}
        }
        body
    }

    /// How much Ollama has to read, in one of a few steps. It would leave out the beginning without a word.
    fn room_for(&self, letters: usize, answer: u32) -> u32 {
        // Three letters for each token is less than any language needs, and there is a reserve for the picture.
        let tokens = (letters / 3) as u32 + answer;
        let fits = ROOMS.into_iter().find(|room| *room >= tokens).unwrap_or(ROOMS[ROOMS.len() - 1]);
        self.room.fetch_max(fits, Ordering::Relaxed).max(fits)
    }

    fn missing(&self, trouble: Trouble) -> ModelError {
        match trouble.into() {
            // "model 'x' not found"
            ModelError::NoSuchModel(_) => ModelError::NoSuchModel(self.model.clone()),
            error => error,
        }
    }
}

#[async_trait]
impl Dialect for Ollama {
    fn who(&self) -> String {
        self.line.who().to_owned()
    }

    fn abilities(&self) -> Abilities {
        *self.abilities.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn warm_up(&self) -> Result<(), ModelError> {
        let about = json!({ "model": self.model });
        let about = self.line.post("/api/show", &about, Duration::from_secs(20)).await;
        let about = about.map_err(|trouble| self.missing(trouble))?;
        if self.only_this_computer && is_elsewhere(&about) {
            return Err(ModelError::Other(format!(
                "{} runs on a computer of Ollama, and the settings say that only this computer may be asked",
                self.model
            )));
        }
        if let Some(can) = about["capabilities"].as_array() {
            let sees = can.iter().any(|ability| ability == "vision");
            self.abilities.lock().unwrap_or_else(PoisonError::into_inner).sees = sees;
        }
        let load = json!({
            "model": self.model, "messages": [], "keep_alive": KEEP,
            "options": { "num_ctx": self.room.load(Ordering::Relaxed) },
        });
        self.line
            .post("/api/chat", &load, PATIENCE_TO_LOAD)
            .await
            .map_err(|trouble| self.missing(trouble))?;
        Ok(())
    }

    async fn ask(&self, question: &Question, reminder: Option<&str>) -> Result<Said, ModelError> {
        let answer = loop {
            let ways = self.manners.ways();
            let body = self.body(question, reminder, &ways);
            match self.line.post("/api/chat", &body, PATIENCE).await {
                Ok(answer) => break answer,
                Err(Trouble::Dislikes(what)) if self.manners.learn(&what, &ways) => {}
                Err(trouble) => return Err(self.missing(trouble)),
            }
        };
        let count = |name: &str| answer[name].as_u64().unwrap_or_default();
        Ok(Said {
            text: answer["message"]["content"].as_str().unwrap_or_default().to_owned(),
            tokens_read: count("prompt_eval_count"),
            tokens_remembered: 0,
            tokens_written: count("eval_count"),
            cut_short: answer["done_reason"] == "length",
        })
    }

    async fn embed(&self, texts: &[String]) -> Option<Result<Vec<Vec<f32>>, ModelError>> {
        let body = json!({ "model": self.model, "input": texts, "keep_alive": KEEP });
        let answer = self.line.post("/api/embed", &body, PATIENCE).await;
        Some(
            answer
                .map_err(|trouble| self.missing(trouble))
                .map(|answer| vectors(answer["embeddings"].as_array())),
        )
    }
}

/// Ollama passes the question on to its own computers. Both what it tells about a model and the name say so.
pub fn is_elsewhere(about: &Value) -> bool {
    about["remote_host"].as_str().is_some_and(|host| !host.is_empty())
        || about["remote_model"].as_str().is_some_and(|model| !model.is_empty())
}

/// The name says that the model runs on a computer of Ollama: `gpt-oss:120b-cloud`.
pub fn sounds_elsewhere(model: &str) -> bool {
    model.split_once(':').is_some_and(|(_, tag)| tag == "cloud" || tag.ends_with("-cloud"))
}
