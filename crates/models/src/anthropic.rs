//! Anthropic's messages. What does not change is marked, so that it is read once and remembered.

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
    speaker::{remind, spell_out},
};

const PATIENCE: Duration = Duration::from_mins(3);
/// Newer models always think a little before they answer, and that counts.
const ROOM_TO_THINK: u32 = 4_000;

const FORMAT: usize = 0;
const EFFORT: usize = 1;
const WISHES: &[Wish] = &[
    Wish { names: &["output_config.format", "json_schema", "structured", "schema"], ways: 1 },
    Wish { names: &["effort", "output_config"], ways: 1 },
];

/// A model of Anthropic.
pub struct Anthropic {
    line: Line,
    model: String,
    manners: Manners,
}

impl Anthropic {
    /// Nothing is asked yet.
    pub fn new(line: Line, model: String) -> Self {
        let line = line.with_headers(&[("anthropic-version", "2023-06-01")]);
        Self { line, model, manners: Manners::new(WISHES, &[]) }
    }

    fn body(&self, question: &Question, reminder: Option<&str>, ways: &[u8]) -> Value {
        let mut instructions = question.instructions.clone();
        if ways[FORMAT] > 0 {
            instructions.push_str(&spell_out(&question.schema));
        }
        let mut messages: Vec<Value> = Vec::new();
        for (index, message) in question.messages.iter().enumerate() {
            let role = if message.speaker == Who::User { "user" } else { "assistant" };
            let mut parts: Vec<Value> = message.parts.iter().map(part).collect();
            // The first part is the task, which stays the same for the whole run.
            if index == 0
                && parts.len() > 1
                && let Some(first) = parts.first_mut()
            {
                first["cache_control"] = json!({ "type": "ephemeral" });
            }
            messages.push(json!({ "role": role, "content": parts }));
        }
        if let Some(why) = reminder {
            messages.push(json!({ "role": "user", "content": remind(why) }));
        }
        let mut output = json!({});
        if ways[FORMAT] == 0 {
            output["format"] = json!({ "type": "json_schema", "schema": question.schema });
        }
        if ways[EFFORT] == 0 {
            output["effort"] = json!("low");
        }
        let system =
            json!([{ "type": "text", "text": instructions, "cache_control": { "type": "ephemeral" } }]);
        let mut body = json!({
            "model": self.model,
            "max_tokens": question.longest_answer + ROOM_TO_THINK,
            "system": system,
            "messages": messages,
        });
        if output.as_object().is_some_and(|output| !output.is_empty()) {
            body["output_config"] = output;
        }
        body
    }
}

fn part(part: &Part) -> Value {
    match part {
        Part::Text(text) => json!({ "type": "text", "text": text }),
        Part::Picture(picture) => {
            let data = BASE64_STANDARD.encode(&picture.bytes);
            let source = json!({ "type": "base64", "media_type": mime(picture.format), "data": data });
            json!({ "type": "image", "source": source })
        }
    }
}

#[async_trait]
impl Dialect for Anthropic {
    fn who(&self) -> String {
        self.line.who().to_owned()
    }

    fn abilities(&self) -> Abilities {
        Abilities { sees: true, ..family::guess(&format!("claude {}", self.model)) }
    }

    async fn warm_up(&self) -> Result<(), ModelError> {
        Ok(())
    }

    async fn ask(&self, question: &Question, reminder: Option<&str>) -> Result<Said, ModelError> {
        let answer = loop {
            let ways = self.manners.ways();
            let body = self.body(question, reminder, &ways);
            match self.line.post("/v1/messages", &body, PATIENCE).await {
                Ok(answer) => break answer,
                Err(Trouble::Dislikes(what)) if self.manners.learn(&what, &ways) => {}
                // "model: claude-x"
                Err(Trouble::Final(ModelError::NoSuchModel(_))) => {
                    return Err(ModelError::NoSuchModel(self.model.clone()));
                }
                Err(trouble) => return Err(trouble.into()),
            }
        };
        if answer["stop_reason"] == "refusal" {
            return Err(ModelError::Other("The model does not want to help with this".into()));
        }
        // Thinking comes in blocks of its own.
        let blocks = answer["content"].as_array().into_iter().flatten();
        let text = blocks.filter(|block| block["type"] == "text").filter_map(|block| block["text"].as_str());
        let count = |name: &str| answer["usage"][name].as_u64().unwrap_or_default();
        let remembered = count("cache_read_input_tokens");
        Ok(Said {
            text: text.collect(),
            tokens_read: count("input_tokens") + count("cache_creation_input_tokens") + remembered,
            tokens_remembered: remembered,
            tokens_written: count("output_tokens"),
            cut_short: answer["stop_reason"] == "max_tokens",
        })
    }

    async fn embed(&self, _texts: &[String]) -> Option<Result<Vec<Vec<f32>>, ModelError>> {
        None
    }
}
