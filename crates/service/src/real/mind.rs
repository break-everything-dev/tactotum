//! The real models and the real pilot.

use std::collections::HashMap;
use std::hash::{BuildHasher as _, RandomState};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use tactotum_core::demonstration::Demonstration;
use tactotum_core::guard::Guard;
use tactotum_core::phone::App;
use tactotum_core::ports::{Model, ModelError, Phone};
use tactotum_core::settings::{ModelService, Provider};
use tactotum_models::{Connector, Offered, Tried};
use tactotum_pilot::{Company, Job, Lesson, Models, Report, Stop};
use tactotum_protocol::{Failure, ModelCard, Secret};

use crate::store::mind_trouble;
use crate::world::{Minds, Pilot};

/// More models than these are forgotten and made anew when they are needed.
const MOST: usize = 16;

/// Models of real services.
///
/// They are kept: what a model has found out about itself while it was warmed up is needed when it is asked.
#[derive(Default)]
pub struct RealMinds {
    kept: Mutex<Kept>,
    /// Keys are told apart by a number, so that they need not be kept.
    numbers: RandomState,
}

#[derive(Default)]
struct Kept {
    /// For whether only this computer may be asked. There is a connector for either.
    connectors: HashMap<bool, Connector>,
    models: HashMap<Name, Arc<dyn Model>>,
}

/// What makes one model another.
#[derive(PartialEq, Eq, Hash)]
struct Name {
    provider: &'static str,
    address: String,
    model: String,
    key: u64,
    only_here: bool,
}

impl RealMinds {
    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn connector(&self, only_here: bool) -> Result<Connector, Failure> {
        let mut kept = self.kept();
        if let Some(connector) = kept.connectors.get(&only_here) {
            return Ok(connector.clone());
        }
        let connector = Connector::new(only_here).map_err(mind_trouble)?;
        kept.connectors.insert(only_here, connector.clone());
        Ok(connector)
    }
}

#[async_trait]
impl Minds for RealMinds {
    fn model(
        &self,
        service: &ModelService,
        model: &str,
        key: Option<&Secret>,
        only_here: bool,
    ) -> Result<Arc<dyn Model>, Failure> {
        let name = Name {
            provider: match service.provider {
                Provider::Ollama => "ollama",
                Provider::OpenAi => "openai",
                Provider::Anthropic => "anthropic",
                Provider::Gemini => "gemini",
            },
            address: service.address.clone(),
            model: model.to_owned(),
            key: self.numbers.hash_one(key.map(|key| key.0.as_str())),
            only_here,
        };
        if let Some(model) = self.kept().models.get(&name) {
            return Ok(model.clone());
        }
        let made = self.connector(only_here)?.model(service, model, key.map(|key| key.0.as_str()));
        let made = made.map_err(mind_trouble)?;
        let mut kept = self.kept();
        if kept.models.len() >= MOST {
            kept.models.clear();
        }
        kept.models.insert(name, made.clone());
        Ok(made)
    }

    async fn list(
        &self,
        service: &ModelService,
        key: Option<&Secret>,
        only_here: bool,
    ) -> Result<Vec<ModelCard>, Failure> {
        let connector = self.connector(only_here)?;
        let offered = connector.list(service, key.map(|key| key.0.as_str())).await.map_err(mind_trouble)?;
        let card = |Offered { model, sees, bytes }| {
            let note = tactotum_core::tried::note(&model);
            ModelCard { model, sees, bytes, note }
        };
        Ok(offered.into_iter().map(card).collect())
    }

    async fn try_out(&self, model: &dyn Model) -> Result<Tried, ModelError> {
        tactotum_models::try_model(model).await
    }
}

/// The pilot.
#[derive(Debug, Clone, Copy)]
pub struct RealPilot;

#[async_trait]
impl Pilot for RealPilot {
    async fn run(
        &self,
        job: Job,
        phone: &dyn Phone,
        models: &Models,
        guard: &Guard,
        company: &dyn Company,
        stop: &Stop,
    ) -> Report {
        tactotum_pilot::run(job, phone, models, guard, company, stop).await
    }

    async fn learn(&self, shown: &Demonstration, apps: &[App], models: &Models) -> Lesson {
        tactotum_pilot::learn(shown, apps, models).await
    }
}

/// Why a model does not answer, and what to do.
pub fn hint(error: &ModelError) -> Option<&'static str> {
    match error {
        ModelError::Unreachable(_) => Some("Is it running, and is its address in the settings right?"),
        ModelError::NotAllowed(_) => {
            Some("Give Tactotum the right key: “tactotum key set”. The keyring has to be open.")
        }
        ModelError::NoSuchModel(_) => {
            Some("“tactotum models” lists those that are there. With Ollama: “ollama pull”.")
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_is_kept_until_something_about_it_changes() {
        let minds = RealMinds::default();
        let ollama = ModelService { provider: Provider::Ollama, address: String::new() };
        let model = |name: &str, key: Option<&str>, only_here| {
            minds.model(&ollama, name, key.map(|key| Secret(key.into())).as_ref(), only_here).unwrap()
        };
        let first = model("small", None, false);
        assert!(Arc::ptr_eq(&first, &model("small", None, false)));
        for other in
            [model("large", None, false), model("small", Some("k"), false), model("small", None, true)]
        {
            assert!(!Arc::ptr_eq(&first, &other));
        }
    }
}
