//! Whatever speaks the language of `OpenAI`: itself, LM Studio, llama.cpp, vLLM, `OpenRouter` and many more.

use std::time::Duration;

use async_trait::async_trait;
use base64::{Engine, prelude::BASE64_STANDARD};
use serde_json::{Value, json};
use tactotum_core::{
    ports::{Abilities, ModelError, Part, Question, Speaker as Who},
    screen::PictureFormat,
};

use crate::{
    Dialect, Said, family,
    http::{Line, Trouble},
    manners::{Manners, Wish},
    schema,
    speaker::{remind, spell_out, vectors},
};

const PATIENCE: Duration = Duration::from_mins(3);

const FORMAT: usize = 0;
const EFFORT: usize = 1;
const LIMIT: usize = 2;
const TEMPERATURE: usize = 3;
const WISHES: &[Wish] = &[
    // The schema, then any object, then nothing but words.
    Wish {
        names: &["response_format", "json_schema", "json_object", "schema", "grammar", "structured"],
        ways: 2,
    },
    // No thinking, hardly any, a little.
    Wish { names: &["reasoning", "effort", "thinking", "chat_template"], ways: 3 },
    // `max_completion_tokens`, then `max_tokens`.
    Wish { names: &["max_completion_tokens", "max_tokens"], ways: 2 },
    Wish { names: &["temperature", "sampling"], ways: 1 },
];

/// Who is behind the common language, as far as it makes a difference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Maker {
    OpenAi,
    OpenRouter,
    Other,
}

/// A model of such a service.
pub struct OpenAi {
    line: Line,
    model: String,
    maker: Maker,
    manners: Manners,
}

impl OpenAi {
    /// Nothing is asked yet.
    pub fn new(line: Line, model: String) -> Self {
        let maker = match line.host() {
            "api.openai.com" => Maker::OpenAi,
            "openrouter.ai" => Maker::OpenRouter,
            _ => Maker::Other,
        };
        // Older servers do not know the new name of the limit and would write without end.
        let limit = u8::from(maker != Maker::OpenAi);
        Self { line, model, maker, manners: Manners::new(WISHES, &[0, 0, limit, 0]) }
    }

    fn body(&self, question: &Question, reminder: Option<&str>, ways: &[u8]) -> Value {
        let mut instructions = question.instructions.clone();
        if ways[FORMAT] > 0 {
            instructions.push_str(&spell_out(&question.schema));
        }
        let mut messages = vec![json!({ "role": "system", "content": instructions })];
        for message in &question.messages {
            let role = if message.speaker == Who::User { "user" } else { "assistant" };
            let only_text = message.parts.iter().all(|part| matches!(part, Part::Text(_)));
            let content = if only_text {
                // Not every server understands a list of parts.
                let texts =
                    message.parts.iter().map(|part| if let Part::Text(text) = part { text } else { "" });
                json!(texts.collect::<Vec<_>>().join("\n\n"))
            } else {
                Value::Array(message.parts.iter().map(part).collect())
            };
            messages.push(json!({ "role": role, "content": content }));
        }
        if let Some(why) = reminder {
            messages.push(json!({ "role": "user", "content": remind(why) }));
        }
        let mut body = json!({ "model": self.model, "messages": messages, "stream": false });
        match ways[FORMAT] {
            0 => {
                // Only OpenAI itself insists on its rules; others would make the model write `null` for nothing.
                let schema = if self.maker == Maker::Other {
                    question.schema.clone()
                } else {
                    schema::strict(&question.schema)
                };
                let named = json!({ "name": "answer", "strict": true, "schema": schema });
                body["response_format"] = json!({ "type": "json_schema", "json_schema": named });
            }
            1 => body["response_format"] = json!({ "type": "json_object" }),
            _ => {}
        }
        self.effort(&mut body, ways[EFFORT]);
        match ways[LIMIT] {
            // What the model thinks counts too.
            0 => body["max_completion_tokens"] = json!(question.longest_answer + 2_000),
            1 => body["max_tokens"] = json!(question.longest_answer),
            _ => {}
        }
        if ways[TEMPERATURE] == 0 && self.maker != Maker::OpenAi {
            body["temperature"] = json!(if reminder.is_some() { 0.4 } else { 0.0 });
        }
        body
    }

    fn effort(&self, body: &mut Value, way: u8) {
        match (self.maker, way) {
            (Maker::OpenAi, 0) => body["reasoning_effort"] = json!("none"),
            (Maker::OpenAi, 1) => body["reasoning_effort"] = json!("minimal"),
            (Maker::OpenAi, 2) => body["reasoning_effort"] = json!("low"),
            (Maker::OpenRouter, 0) => body["reasoning"] = json!({ "enabled": false }),
            (Maker::OpenRouter, 1) => body["reasoning"] = json!({ "effort": "low" }),
            // This is how vLLM and llama.cpp are told; others do not mind.
            (Maker::Other, 0) => body["chat_template_kwargs"] = json!({ "enable_thinking": false }),
            _ => {}
        }
    }
}

fn part(part: &Part) -> Value {
    match part {
        Part::Text(text) => json!({ "type": "text", "text": text }),
        Part::Picture(picture) => {
            let kind = mime(picture.format);
            let url = format!("data:{kind};base64,{}", BASE64_STANDARD.encode(&picture.bytes));
            json!({ "type": "image_url", "image_url": { "url": url, "detail": "high" } })
        }
    }
}

/// How the format of a picture is called on the internet.
pub const fn mime(format: PictureFormat) -> &'static str {
    match format {
        PictureFormat::Jpeg => "image/jpeg",
        PictureFormat::Png => "image/png",
    }
}

#[async_trait]
impl Dialect for OpenAi {
    fn who(&self) -> String {
        self.line.who().to_owned()
    }

    fn abilities(&self) -> Abilities {
        family::guess(&self.model)
    }

    async fn warm_up(&self) -> Result<(), ModelError> {
        // Servers at home load a model with its first question. The answer does not matter, only that there is one.
        let body = json!({
            "model": self.model, "messages": [{ "role": "user", "content": "Say OK." }], "max_tokens": 1,
        });
        if self.maker != Maker::Other {
            return Ok(());
        }
        match self.line.post("/chat/completions", &body, Duration::from_mins(5)).await {
            Ok(_) | Err(Trouble::Dislikes(_)) => Ok(()),
            Err(trouble) => Err(trouble.into()),
        }
    }

    async fn ask(&self, question: &Question, reminder: Option<&str>) -> Result<Said, ModelError> {
        let answer = loop {
            let ways = self.manners.ways();
            let body = self.body(question, reminder, &ways);
            match self.line.post("/chat/completions", &body, PATIENCE).await {
                Ok(answer) => break answer,
                Err(Trouble::Dislikes(what)) if self.manners.learn(&what, &ways) => {}
                Err(trouble) => return Err(trouble.into()),
            }
        };
        let choice = &answer["choices"][0];
        if let Some(refusal) = choice["message"]["refusal"].as_str().filter(|refusal| !refusal.is_empty()) {
            tracing::debug!(refusal, "the model has refused");
            return Err(ModelError::Other("The model does not want to help with this".into()));
        }
        let usage = &answer["usage"];
        let count = |place: &str| usage.pointer(place).and_then(Value::as_u64).unwrap_or_default();
        Ok(Said {
            text: content(&choice["message"]["content"]),
            tokens_read: count("/prompt_tokens"),
            tokens_remembered: count("/prompt_tokens_details/cached_tokens"),
            tokens_written: count("/completion_tokens"),
            cut_short: choice["finish_reason"] == "length",
        })
    }

    async fn embed(&self, texts: &[String]) -> Option<Result<Vec<Vec<f32>>, ModelError>> {
        let body = json!({ "model": self.model, "input": texts });
        let answer = self.line.post("/embeddings", &body, PATIENCE).await;
        Some(answer.map_err(ModelError::from).map(|answer| {
            let data: Vec<Value> =
                answer["data"].as_array().into_iter().flatten().map(|one| one["embedding"].clone()).collect();
            vectors(Some(&data))
        }))
    }
}

/// A text, or a list of parts with texts in them.
fn content(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(parts) => parts.iter().filter_map(|part| part["text"].as_str()).collect(),
        _ => String::new(),
    }
}
