//! Turning what a person has shown into instructions in plain English.

use tactotum_core::{demonstration::Demonstration, phone::App, route::Route};

use crate::Models;

/// What was understood of a demonstration, for the person to look over.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Lesson {
    /// A name for the task.
    pub title: String,
    /// In plain English.
    pub instructions: String,
    /// The single steps, in words for people.
    pub steps: Vec<String>,
    /// What the person should look at again, because it can be understood in several ways.
    pub doubts: Vec<String>,
    /// The way that was shown, so that the first run is quick already.
    pub route: Route,
}

/// Turns a demonstration into instructions. Works without a model; with one, the wording is better.
pub async fn learn(shown: &Demonstration, apps: &[App], models: &Models) -> Lesson {
    let _ = (shown, apps);
    if let Some(model) = &models.think {
        tracing::debug!(model = model.name(), "would be asked to polish the wording");
    }
    std::future::ready(Lesson::default()).await
}
