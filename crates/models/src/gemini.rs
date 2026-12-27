//! Google's Gemini, in its own language. The one it shares with others cannot switch off thinking on every model.

use std::time::Duration;

use async_trait::async_trait;
use base64::{Engine, prelude::BASE64_STANDARD};
use serde_json::{Value, json};
use tactotum_core::ports::{Abilities, ModelError, Part, Question, Speaker as Who};

use crate::{
    Dialect, Said, family,
    http::{Line, Trouble},
    manners::{Manners, Wish},
    openai::mime,
    speaker::{remind, spell_out, vectors},
};

const PATIENCE: Duration = Duration::from_mins(3);
/// Some models think even when told not to, and that counts.
const ROOM_TO_THINK: u32 = 2_000;

const THINKING: usize = 0;
const FORMAT: usize = 1;
const WISHES: &[Wish] = &[
    // `minimal`, `low`, a budget of nothing.
    Wish { names: &["thinking", "budget"], ways: 3 },
    // By its old name, by its new one.
    Wish { names: &["schema", "responseformat", "response_format", "mime"], ways: 2 },
];

/// A model of Google.
pub struct Gemini {
    line: Line,
    model: String,
    manners: Manners,
}

impl Gemini {
    /// Nothing is asked yet.
    pub fn new(line: Line, model: &str) -> Self {
        let model = model.trim_start_matches("models/").to_owned();
        // Before 3 there were only budgets.
        let old = model.contains("gemini-2");
        Self { line, model, manners: Manners::new(WISHES, &[if old { 2 } else { 0 }, 0]) }
    }

    fn body(question: &Question, reminder: Option<&str>, ways: &[u8]) -> Value {
        let mut instructions = question.instructions.clone();
        if usize::from(ways[FORMAT]) >= usize::from(WISHES[FORMAT].ways) {
            instructions.push_str(&spell_out(&question.schema));
        }
        let mut contents: Vec<Value> = question
            .messages
            .iter()
            .map(|message| {
                let role = if message.speaker == Who::User { "user" } else { "model" };
                json!({ "role": role, "parts": message.parts.iter().map(part).collect::<Vec<_>>() })
            })
            .collect();
        if let Some(why) = reminder {
            contents.push(json!({ "role": "user", "parts": [{ "text": remind(why) }] }));
        }
        let mut config = json!({ "maxOutputTokens": question.longest_answer + ROOM_TO_THINK });
        match ways[FORMAT] {
            0 => {
                config["responseMimeType"] = json!("application/json");
                config["responseJsonSchema"] = question.schema.clone();
            }
            1 => {
                let text = json!({ "mimeType": "APPLICATION_JSON", "schema": question.schema });
                config["responseFormat"] = json!({ "text": text });
            }
            _ => {}
        }
        match ways[THINKING] {
            0 => config["thinkingConfig"] = json!({ "thinkingLevel": "minimal" }),
            1 => config["thinkingConfig"] = json!({ "thinkingLevel": "low" }),
            2 => config["thinkingConfig"] = json!({ "thinkingBudget": 0 }),
            _ => {}
        }
        json!({
            "systemInstruction": { "parts": [{ "text": instructions }] },
            "contents": contents,
            "generationConfig": config,
        })
    }
}

fn part(part: &Part) -> Value {
    match part {
        Part::Text(text) => json!({ "text": text }),
        Part::Picture(picture) => {
            let data = BASE64_STANDARD.encode(&picture.bytes);
            json!({ "inlineData": { "mimeType": mime(picture.format), "data": data } })
        }
    }
}

#[async_trait]
impl Dialect for Gemini {
    fn who(&self) -> String {
        self.line.who().to_owned()
    }

    fn abilities(&self) -> Abilities {
        family::guess(&self.model)
    }

    async fn warm_up(&self) -> Result<(), ModelError> {
        Ok(())
    }

    async fn ask(&self, question: &Question, reminder: Option<&str>) -> Result<Said, ModelError> {
        let path = format!("/v1beta/models/{}:generateContent", self.model);
        let answer = loop {
            let ways = self.manners.ways();
            let body = Self::body(question, reminder, &ways);
            match self.line.post(&path, &body, PATIENCE).await {
                Ok(answer) => break answer,
                Err(Trouble::Dislikes(what)) if self.manners.learn(&what, &ways) => {}
                // A wrong key is a bad request here.
                Err(Trouble::Dislikes(what)) if what.contains("API key") => {
                    return Err(ModelError::NotAllowed(self.who()));
                }
                Err(Trouble::Final(ModelError::NoSuchModel(_))) => {
                    return Err(ModelError::NoSuchModel(self.model.clone()));
                }
                Err(trouble) => return Err(trouble.into()),
            }
        };
        let candidate = &answer["candidates"][0];
        let reason = candidate["finishReason"].as_str().unwrap_or_default();
        let blocked = answer["promptFeedback"]["blockReason"].is_string()
            || matches!(reason, "SAFETY" | "PROHIBITED_CONTENT" | "BLOCKLIST" | "SPII" | "RECITATION");
        if blocked {
            return Err(ModelError::Other("The model does not want to help with this".into()));
        }
        let parts = candidate["content"]["parts"].as_array().into_iter().flatten();
        let text = parts.filter(|part| part["thought"] != true).filter_map(|part| part["text"].as_str());
        let count = |name: &str| answer["usageMetadata"][name].as_u64().unwrap_or_default();
        Ok(Said {
            text: text.collect(),
            tokens_read: count("promptTokenCount"),
            tokens_remembered: count("cachedContentTokenCount"),
            tokens_written: count("candidatesTokenCount") + count("thoughtsTokenCount"),
            cut_short: reason == "MAX_TOKENS",
        })
    }

    async fn embed(&self, texts: &[String]) -> Option<Result<Vec<Vec<f32>>, ModelError>> {
        let model = format!("models/{}", self.model);
        let one = |text: &String| json!({ "model": model, "content": { "parts": [{ "text": text }] } });
        let body = json!({ "requests": texts.iter().map(one).collect::<Vec<_>>() });
        let answer = self.line.post(&format!("/v1beta/{model}:batchEmbedContents"), &body, PATIENCE).await;
        Some(answer.map_err(ModelError::from).map(|answer| {
            let all: Vec<Value> = answer["embeddings"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|one| one["values"].clone())
                .collect();
            vectors(Some(&all))
        }))
    }
}
