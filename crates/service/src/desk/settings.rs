//! Settings, models and keys.

use std::sync::Arc;
use std::time::Instant;

use serde_json::json;
use tactotum_core::ports::{Message, Model, Part, Question, Speaker};
use tactotum_core::settings::{ModelChoice, ModelSet, Settings};
use tactotum_pilot::Models;
use tactotum_protocol::{Failure, ModelCard, News, Reply, Secret, SettingsCard};

use super::Desk;
use crate::store::{failure, told};

/// What a key is called in the keyring.
fn key_name(service: &str) -> String {
    format!("key/{service}")
}

impl Desk {
    /// Reads the file again after somebody has changed it.
    pub fn read_settings(&self) {
        let loaded = self.store.settings.load();
        let mut state = self.state();
        let before = (state.settings.clone(), state.settings_problem.clone());
        match loaded {
            Ok(settings) => (state.settings, state.settings_problem) = (settings, None),
            // The former ones stay in force.
            Err(error) => state.settings_problem = Some(told(error)),
        }
        let changed = before != (state.settings.clone(), state.settings_problem.clone());
        drop(state);
        if changed {
            self.settings_have_changed();
        }
    }

    pub fn save_settings(&self, settings: Settings) -> Result<(), Failure> {
        self.store.settings.save(&settings).map_err(told)?;
        let mut state = self.state();
        (state.settings, state.settings_problem) = (settings, None);
        drop(state);
        self.settings_have_changed();
        Ok(())
    }

    fn settings_have_changed(&self) {
        self.tell(News::Settings);
        // Notices may come earlier now, and old things may go.
        self.agenda_changed.notify_one();
        if let Err(failure) = self.tidy() {
            tracing::warn!(%failure, "could not tidy up");
        }
    }

    pub async fn settings_card(&self) -> SettingsCard {
        let settings = self.state().settings.clone();
        let keyring = self.world.keyring.is_there().await;
        let mut keys = Vec::new();
        for service in settings.services.keys().filter(|_| keyring) {
            if self.world.keyring.has(&key_name(service)).await {
                keys.push(service.clone());
            }
        }
        SettingsCard {
            settings,
            keys,
            keyring,
            tasks_folder: self.store.tasks.path().to_string_lossy().into_owned(),
            films_bytes: self.store.films.bytes(),
        }
    }

    pub async fn set_key(&self, service: &str, key: Option<&Secret>) -> Result<(), Failure> {
        let name = key_name(service);
        match key {
            Some(key) if key.0.trim().is_empty() => return Err(failure("the key is empty", None)),
            Some(key) => {
                let label = format!("Tactotum: the key for {service}");
                self.world.keyring.put(&name, &label, key).await?;
            }
            None => self.world.keyring.forget(&name).await?,
        }
        self.tell(News::Settings);
        Ok(())
    }

    /// The models that a service has.
    pub async fn models_of(&self, service: &str) -> Result<Vec<ModelCard>, Failure> {
        let known = self.state().settings.services.get(service).cloned();
        let known = known.ok_or_else(|| no_such_service(service))?;
        let key = self.key(service).await;
        self.world.minds.list(&known, key).await
    }

    /// The key of a service. Many need none, so a keyring that is locked or missing is no trouble yet.
    async fn key(&self, service: &str) -> Option<Secret> {
        self.world.keyring.get(&key_name(service)).await.unwrap_or_else(|failure| {
            tracing::info!(service, %failure, "going on without a key");
            None
        })
    }

    /// One model.
    pub async fn model(&self, choice: &ModelChoice) -> Result<Arc<dyn Model>, Failure> {
        let service = self.state().settings.services.get(&choice.service).cloned();
        let service = service.ok_or_else(|| no_such_service(&choice.service))?;
        let key = self.key(&choice.service).await;
        self.world.minds.model(&service, choice, key)
    }

    /// The models that a task uses. If there are none, only what is known already can be done.
    pub async fn models_for(&self, wanted: Option<&str>) -> Result<Models, Failure> {
        let Some(set) = self.model_set(wanted)? else {
            return if self.world.minds.are_needed() {
                Ok(Models::default())
            } else {
                // Made-up models need no choice.
                let any = ModelChoice::default();
                let model = self.world.minds.model(&any_service(), &any, None)?;
                Ok(Models { decide: Some(model), see: None, think: None })
            };
        };
        let mut models = Models { decide: Some(self.model(&set.decide).await?), see: None, think: None };
        if let Some(choice) = &set.see {
            models.see = Some(self.model(choice).await?);
        }
        if let Some(choice) = &set.think {
            models.think = Some(self.model(choice).await?);
        }
        Ok(models)
    }

    /// The model that decides, unless a task says otherwise.
    pub fn usual_choice(&self) -> Result<Option<ModelChoice>, Failure> {
        Ok(self.model_set(None)?.map(|set| set.decide))
    }

    fn model_set(&self, wanted: Option<&str>) -> Result<Option<ModelSet>, Failure> {
        let state = self.state();
        let sets = &state.settings.models;
        if let Some(name) = wanted {
            return sets.get(name).cloned().map(Some).ok_or_else(|| {
                failure(
                    format!("there are no models called “{name}” in the settings"),
                    "Choose others for this task.",
                )
            });
        }
        // With just one set, there is nothing to choose.
        Ok(sets.get(&state.settings.usual_models).or_else(|| sets.values().next()).cloned())
    }

    /// The model that makes the journal searchable by meaning.
    pub async fn search_model(&self) -> Option<Arc<dyn Model>> {
        let choice = self.model_set(None).ok().flatten()?.search?;
        self.model(&choice).await.ok()
    }

    /// Asks a model something small.
    pub async fn try_model(&self, choice: &ModelChoice) -> Result<Reply, Failure> {
        let model = self.model(choice).await?;
        let wrong = |error: tactotum_core::ports::ModelError| failure(error.to_string(), None);
        model.warm_up().await.map_err(wrong)?;
        let question = Question {
            instructions: "Answer with JSON.".to_owned(),
            messages: vec![Message {
                speaker: Speaker::User,
                parts: vec![Part::Text("Say yes.".to_owned())],
            }],
            schema: json!({
                "type": "object",
                "properties": { "yes": { "type": "boolean" } },
                "required": ["yes"],
                "additionalProperties": false,
            }),
            longest_answer: 50,
        };
        let begun = Instant::now();
        model.ask(&question).await.map_err(wrong)?;
        Ok(Reply::Tried { millis: begun.elapsed().as_millis() as u64, sees: model.abilities().sees })
    }
}

fn any_service() -> tactotum_core::settings::ModelService {
    tactotum_core::settings::ModelService {
        provider: tactotum_core::settings::Provider::Ollama,
        address: String::new(),
    }
}

fn no_such_service(name: &str) -> Failure {
    failure(
        format!("there is no service called “{name}” in the settings"),
        "Add it there, or choose another one.",
    )
}
