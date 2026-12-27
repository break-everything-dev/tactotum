//! What the owner has decided for all tasks. Kept in `settings.toml`, which people may edit.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Which kind of service a model is asked from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    /// Ollama, on this computer or another one.
    Ollama,
    /// Whatever speaks the language of `OpenAI`: itself, LM Studio, llama.cpp, vLLM, `OpenRouter`.
    OpenAi,
    /// Anthropic.
    Anthropic,
    /// Google's Gemini.
    Gemini,
}

/// A place where models can be asked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelService {
    /// Which language it speaks.
    pub provider: Provider,
    /// Where it is. Empty: the usual address of the provider.
    #[serde(default)]
    pub address: String,
}

/// A model of a service: `{ service = "ollama", model = "qwen3-vl:8b" }`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ModelChoice {
    /// The name of a [`ModelService`] in the settings.
    pub service: String,
    /// What the service calls the model.
    pub model: String,
}

/// Which model does what. Only `decide` is needed; the others fall back to it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelSet {
    /// Decides about the next step. Asked often, so it should be quick.
    pub decide: ModelChoice,
    /// Looks at pictures, if `decide` cannot see.
    pub see: Option<ModelChoice>,
    /// Is asked when `decide` is stuck, and writes the memory. Asked seldom, so it may be slow and clever.
    pub think: Option<ModelChoice>,
    /// Makes the journal searchable by meaning.
    pub search: Option<ModelChoice>,
}

/// Light or dark.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    /// As the desktop has it.
    #[default]
    System,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
}

/// All settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Light or dark.
    pub theme: Theme,
    /// Runs, films and pictures are thrown away after this many days.
    pub keep_days: u32,
    /// Tell the owner this many minutes before a task is due. Zero: do not.
    pub notice_minutes: u32,
    /// Show the notice on the phone too.
    pub notice_on_phone: bool,
    /// A task that could not start on time, because the laptop slept or the phone was away, is made up for if that
    /// is possible within this many minutes.
    pub late_minutes: u32,
    /// "Later" puts a task off by this many minutes.
    pub later_minutes: u32,
    /// Wake this computer from sleep shortly before a task is due. Off at first: a laptop in a bag should not wake up.
    pub wake_computer: bool,
    /// Somebody is using the phone if it was touched within this many seconds.
    pub in_use_seconds: u32,
    /// Keep the screen of the phone dark while a task runs.
    pub keep_dark: bool,
    /// Lock the phone after a task, if it was locked before.
    pub lock_after: bool,
    /// Record the sound of the phone with the film.
    pub film_sound: bool,
    /// Never ask a service on another computer.
    pub only_this_computer: bool,
    /// Places where models can be asked, by name.
    pub services: BTreeMap<String, ModelService>,
    /// Sets of models, by name.
    pub models: BTreeMap<String, ModelSet>,
    /// The set that tasks use unless they name another.
    pub usual_models: String,
    /// Packages that are out of bounds in addition to those that Tactotum knows.
    pub out_of_bounds: Vec<String>,
    /// Packages that looked like dealing with money and do not. Has no effect on those that Tactotum knows.
    pub harmless: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        let ollama = ModelService { provider: Provider::Ollama, address: String::new() };
        Self {
            theme: Theme::System,
            keep_days: 3,
            notice_minutes: 5,
            notice_on_phone: true,
            late_minutes: 120,
            later_minutes: 15,
            wake_computer: false,
            in_use_seconds: 60,
            keep_dark: false,
            lock_after: true,
            film_sound: false,
            only_this_computer: false,
            services: BTreeMap::from([("ollama".into(), ollama)]),
            models: BTreeMap::new(),
            usual_models: String::new(),
            out_of_bounds: Vec::new(),
            harmless: Vec::new(),
        }
    }
}
