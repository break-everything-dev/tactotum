//! Trying a model out: does it answer, how quickly, and does it really see?

use std::time::Instant;

use base64::{Engine, prelude::BASE64_STANDARD};
use serde_json::{Value, json};
use tactotum_core::{
    ports::{Message, Model, ModelError, Part, Question, Speaker},
    screen::{Generation, Picture, PictureFormat, Size},
};

/// What came of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tried {
    /// How long an answer took, in milliseconds, once the model was ready.
    pub millis: u64,
    /// It has seen what is in a picture, and has not merely said that it can.
    pub sees: bool,
}

/// A white square of 96 pixels with a red disc in the middle.
const DISC: &str = include_str!("disc.png.base64");

/// Asks a small question and shows a small picture.
pub async fn try_model(model: &dyn Model) -> Result<Tried, ModelError> {
    model.warm_up().await?;
    // The first answer may still pay for something that is remembered afterwards.
    model.ask(&sum(3, 4)).await?;
    let began = Instant::now();
    let answer = model.ask(&sum(5, 6)).await?;
    let millis = u64::try_from(began.elapsed().as_millis()).unwrap_or(u64::MAX);
    if answer.value["sum"] != 11 {
        return Err(ModelError::Nonsense("it cannot add five and six".into()));
    }
    // A model that cannot see either says so with an error or makes something up.
    let sees = match model.ask(&what_is_it()).await {
        Ok(answer) => answer.value["shape"] == "circle" && answer.value["colour"] == "red",
        Err(ModelError::Unreachable(who)) => return Err(ModelError::Unreachable(who)),
        Err(error) => {
            tracing::debug!(%error, "the model cannot see");
            false
        }
    };
    Ok(Tried { millis, sees })
}

fn question(parts: Vec<Part>, properties: &Value) -> Question {
    let names: Vec<&String> =
        properties.as_object().into_iter().flat_map(|properties| properties.keys()).collect();
    Question {
        instructions: "You answer with JSON.".into(),
        messages: vec![Message { speaker: Speaker::User, parts }],
        schema: json!({
            "type": "object", "properties": properties, "required": names, "additionalProperties": false,
        }),
        longest_answer: 60,
    }
}

fn sum(one: u32, other: u32) -> Question {
    let text = format!("How much is {one} + {other}?");
    question(vec![Part::Text(text)], &json!({ "sum": { "type": "integer" } }))
}

fn what_is_it() -> Question {
    let size = Size { width: 96, height: 96 };
    let picture = Picture {
        generation: Generation::default(),
        format: PictureFormat::Png,
        size,
        screen: size,
        bytes: BASE64_STANDARD.decode(DISC.trim()).unwrap_or_default(),
    };
    let properties = json!({
        "shape": { "type": "string", "enum": ["circle", "square", "triangle", "nothing"] },
        "colour": { "type": "string", "enum": ["red", "green", "blue", "yellow", "black", "white"] },
    });
    let text = "What is in the picture, and which colour does it have?".to_owned();
    question(vec![Part::Picture(picture), Part::Text(text)], &properties)
}
