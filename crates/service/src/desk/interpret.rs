//! Schedules that only a model understands.

use std::time::Duration;

use jiff::civil::DateTime;
use serde_json::json;
use tactotum_core::ports::{Message, Part, Question, Speaker};
use tactotum_core::schedule::{self, Schedule, Understood};
use tactotum_core::text::plain;
use tactotum_protocol::{Failure, Reading};

use super::Desk;
use crate::store::{failure, mind_trouble};

/// Whoever writes a schedule is waiting.
const PATIENCE: Duration = Duration::from_secs(60);
/// More of it nobody needs to say when something is due.
const LONGEST: usize = 300;

impl Desk {
    /// Has a model say in our words what somebody means. The answer has to be one of our own sentences to the letter, so
    /// whatever a model makes up is either a schedule that can be read back or nothing.
    pub async fn interpret(&self, when: &str) -> Result<Reading, Failure> {
        let now = self.world.clock.zone().to_datetime(self.now());
        let wrong = match schedule::read(when, now) {
            Ok(understood) => return Ok(self.reading(&Ok(understood))),
            Err(wrong) => wrong,
        };
        let not_understood = || Failure { what: wrong.what.clone(), hint: Some(wrong.hint.clone()) };
        if wrong.hopeless {
            return Err(not_understood());
        }
        let Some(schedule) = self.ask_what_is_meant(when, now).await? else { return Err(not_understood()) };
        let notes = vec!["A model has put it into these words. Look whether they are right.".to_owned()];
        Ok(self.reading(&Ok(Understood { schedule, notes })))
    }

    async fn ask_what_is_meant(&self, when: &str, now: DateTime) -> Result<Option<Schedule>, Failure> {
        let Some(model) = self.models_for(None).await?.decide else { return Ok(None) };
        let instructions = format!(
            "Somebody has written when something should be done. Say the same in our words. {}\n\n\
             Answer with JSON: {{\"sentence\": \"...\"}}. If none of these forms fits, or if it is not clear what is \
             meant, answer {{\"sentence\": \"\"}}. Never guess.",
            schedule::SENTENCES
        );
        let text =
            format!("It is {}.\n\nWHEN\n{}", now.strftime("%A, %-d %B %Y, %H:%M"), plain(when, LONGEST));
        let question = Question {
            instructions,
            messages: vec![Message { speaker: Speaker::User, parts: vec![Part::Text(text)] }],
            schema: json!({
                "type": "object",
                "properties": { "sentence": { "type": "string" } },
                "required": ["sentence"],
                "additionalProperties": false,
            }),
            longest_answer: 200,
        };
        let asked = tokio::time::timeout(PATIENCE, model.ask(&question)).await;
        let Ok(answer) = asked else {
            return Err(failure(
                "the model takes too long",
                "Say it in other words, such as “weekdays at 8”.",
            ));
        };
        let answer = answer.map_err(mind_trouble)?;
        let sentence = answer.value["sentence"].as_str().unwrap_or_default();
        Ok(schedule::from_model(sentence, now).ok())
    }
}
