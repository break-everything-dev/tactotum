//! Makes models out of what the settings say.

use std::{sync::Arc, time::Duration};

use serde_json::Value;
use tactotum_core::{
    ports::{Model, ModelError},
    settings::{ModelService, Provider},
};

use crate::{
    address::Address,
    anthropic::Anthropic,
    family,
    gemini::Gemini,
    http::{Door, Http, Key, Line},
    ollama::{Ollama, is_elsewhere, sounds_elsewhere},
    openai::OpenAi,
    speaker::Speaker,
};

/// To list what there is.
const PATIENCE: Duration = Duration::from_secs(20);

/// Knows how to reach every kind of service. Make one and keep it: it holds the connections.
#[derive(Debug, Clone)]
pub struct Connector {
    http: Http,
}

/// A model that a service offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offered {
    /// What the service calls it.
    pub model: String,
    /// It understands pictures. `None`: the service does not say, and the name does not either.
    pub sees: Option<bool>,
    /// How large it is, if it runs on this computer.
    pub bytes: Option<u64>,
}

impl Connector {
    /// Gets ready to ask. With `only_this_computer` no question ever leaves it: other addresses are refused, and so
    /// are the models that Ollama passes on.
    pub fn new(only_this_computer: bool) -> Result<Self, ModelError> {
        Ok(Self { http: Http::new(only_this_computer)? })
    }

    /// A model of a service. Asks nobody yet.
    pub fn model(
        &self,
        service: &ModelService,
        model: &str,
        key: Option<&str>,
    ) -> Result<Arc<dyn Model>, ModelError> {
        let model = model.trim().to_owned();
        if model.is_empty() {
            return Err(ModelError::Other("No model has been chosen".into()));
        }
        let line = self.line(service, key)?;
        let only_here = self.http.only_this_computer();
        Ok(match service.provider {
            Provider::Ollama if only_here && sounds_elsewhere(&model) => {
                return Err(ModelError::Other(format!(
                    "{model} runs on a computer of Ollama, and the settings say that only this computer may be asked"
                )));
            }
            Provider::Ollama => Arc::new(Speaker::new(model.clone(), Ollama::new(line, model, only_here))),
            Provider::OpenAi => Arc::new(Speaker::new(model.clone(), OpenAi::new(line, model))),
            Provider::Anthropic => Arc::new(Speaker::new(model.clone(), Anthropic::new(line, model))),
            Provider::Gemini => Arc::new(Speaker::new(model.clone(), Gemini::new(line, &model))),
        })
    }

    /// The models that a service has, by name.
    pub async fn list(&self, service: &ModelService, key: Option<&str>) -> Result<Vec<Offered>, ModelError> {
        let line = self.line(service, key)?;
        let (path, list) = match service.provider {
            Provider::Ollama => ("/api/tags", "models"),
            Provider::OpenAi => ("/models", "data"),
            Provider::Anthropic => ("/v1/models?limit=200", "data"),
            Provider::Gemini => ("/v1beta/models?pageSize=200", "models"),
        };
        let answer = match service.provider {
            Provider::Anthropic => {
                line.with_headers(&[("anthropic-version", "2023-06-01")]).get(path, PATIENCE).await
            }
            _ => line.get(path, PATIENCE).await,
        }?;
        let only_here = self.http.only_this_computer();
        let models = answer[list].as_array().into_iter().flatten();
        let mut offered: Vec<Offered> = models
            .filter(|about| !(only_here && is_elsewhere(about)))
            .filter_map(|about| offer(service.provider, about))
            .filter(|offered| !(only_here && sounds_elsewhere(&offered.model)))
            .collect();
        offered.sort_by(|one, other| one.model.cmp(&other.model));
        offered.dedup_by(|one, other| one.model == other.model);
        Ok(offered)
    }

    fn line(&self, service: &ModelService, key: Option<&str>) -> Result<Line, ModelError> {
        let address = Address::read(service.provider, &service.address)?;
        let (name, door) = match service.provider {
            Provider::Ollama => ("Ollama", Door::Bearer),
            Provider::OpenAi if address.host() == "api.openai.com" => ("OpenAI", Door::Bearer),
            Provider::OpenAi => ("", Door::Bearer),
            Provider::Anthropic => ("Anthropic", Door::Header("x-api-key")),
            Provider::Gemini => ("Google", Door::Header("x-goog-api-key")),
        };
        let who = if name.is_empty() { address.host().to_owned() } else { name.to_owned() };
        self.http.line(address, who, key.and_then(Key::new), door)
    }
}

/// What a line in the list of a service says.
fn offer(provider: Provider, about: &Value) -> Option<Offered> {
    let name = |field: &str| about[field].as_str().filter(|name| !name.is_empty()).map(ToOwned::to_owned);
    let has = |list: &Value, word: &str| list.as_array().map(|list| list.iter().any(|one| one == word));
    match provider {
        Provider::Ollama => {
            let model = name("model").or_else(|| name("name"))?;
            let sees = has(&about["capabilities"], "vision").unwrap_or_else(|| family::guess(&model).sees);
            Some(Offered {
                sees: Some(sees),
                bytes: about["size"].as_u64().filter(|bytes| *bytes > 0),
                model,
            })
        }
        Provider::OpenAi => {
            let model = name("id")?;
            let sees = has(&about["architecture"]["input_modalities"], "image")
                .or_else(|| has(&about["capabilities"], "multimodal"))
                .or_else(|| family::guess(&model).sees.then_some(true));
            Some(Offered { model, sees, bytes: None })
        }
        Provider::Anthropic => Some(Offered { model: name("id")?, sees: Some(true), bytes: None }),
        Provider::Gemini => {
            // The list also has models that make pictures or read aloud.
            if has(&about["supportedGenerationMethods"], "generateContent") == Some(false) {
                return None;
            }
            let model = name("name")?.trim_start_matches("models/").to_owned();
            let sees = family::guess(&model).sees;
            Some(Offered { model, sees: Some(sees), bytes: None })
        }
    }
}
