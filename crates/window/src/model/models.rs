//! Which models there are, where they come from, and which of them does what.

use serde::Serialize;
use tactotum_core::settings::{ModelChoice, ModelService, ModelSet, Provider, Settings};
use tactotum_protocol::ModelCard;

use super::settings::{Asked, Choice, size};
use super::time::counted;

/// The set that the simple choice of a model fills in.
const FIRST_SET: &str = "Usual";

/// Everything about models.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Models {
    /// Every model that is known, of every service.
    pub options: Vec<Choice>,
    /// The one that decides.
    pub decide: String,
    /// Its state in a sentence: what is wrong with it, or how quick it was.
    pub words: String,
    /// `good`, `bad` or `none`
    pub state: &'static str,
    pub trying: bool,
    pub jobs: Vec<Job>,
    pub sets: Vec<Choice>,
    pub set: String,
    pub usual: String,
    pub services: Vec<Service>,
    pub only_here: bool,
    /// There is none, and what to do.
    pub advice: String,
}

/// What a model can be used for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Job {
    pub key: &'static str,
    pub title: &'static str,
    pub note: &'static str,
    pub options: Vec<Choice>,
    pub chosen: String,
}

/// A place where models can be asked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Service {
    pub key: String,
    pub provider: &'static str,
    pub address: String,
    /// It needs a key.
    pub locked: bool,
    pub has_key: bool,
    /// What people call it.
    pub label: String,
    /// `3 models`, or what is wrong.
    pub state: String,
    pub trouble: bool,
}

/// `service/model`, by which the page knows a choice. A name of a service has no stroke in it.
fn key_of(choice: &ModelChoice) -> String {
    if choice.model.is_empty() { String::new() } else { format!("{}/{}", choice.service, choice.model) }
}

/// The other way round.
pub fn choice_of(key: &str) -> Option<ModelChoice> {
    let (service, model) = key.split_once('/')?;
    Some(ModelChoice { service: service.into(), model: model.into() })
}

/// The set that is looked at.
fn set_of<'a>(settings: &'a Settings, asked: &'a str) -> &'a str {
    if !asked.is_empty() && settings.models.contains_key(asked) {
        asked
    } else if settings.usual_models.is_empty() {
        settings.models.keys().next().map_or(FIRST_SET, String::as_str)
    } else {
        &settings.usual_models
    }
}

/// Everything about models. `keys` are the services that have one.
pub fn models(settings: &Settings, keys: &[String], asked: &Asked) -> Models {
    let name = set_of(settings, &asked.set).to_owned();
    let set = settings.models.get(&name).cloned().unwrap_or_default();
    let options = options(settings, asked, &set);
    let decide = key_of(&set.decide);
    let found = asked.models.values().flatten().flatten().count();
    let (words, state) = match asked.tried.get(&decide) {
        _ if decide.is_empty() => (String::new(), "none"),
        _ if asked.trying == decide => ("Asking it something small…".into(), "none"),
        Some((words, good)) => (words.clone(), if *good { "good" } else { "bad" }),
        None => (note_of(asked, &set.decide), "none"),
    };
    Models {
        jobs: jobs(&set, &options),
        decide,
        words,
        state,
        trying: !asked.trying.is_empty(),
        sets: settings.models.keys().map(|name| Choice { key: name.clone(), words: name.clone() }).collect(),
        usual: settings.usual_models.clone(),
        services: settings.services.iter().map(|(name, service)| place(name, service, keys, asked)).collect(),
        only_here: settings.only_this_computer,
        advice: if found == 0 && !asked.models.is_empty() { advice(settings) } else { String::new() },
        options,
        set: name,
    }
}

fn advice(settings: &Settings) -> String {
    if settings.services.values().all(|service| service.provider == Provider::Ollama) {
        "No model has been found. Install Ollama from ollama.com and fetch one that can see, for instance with \
         “ollama pull qwen3-vl:8b”; it needs about 8 GB of memory on the graphics card. Or add a service below."
            .into()
    } else {
        "None of the services below has told us about a model.".into()
    }
}

fn options(settings: &Settings, asked: &Asked, set: &ModelSet) -> Vec<Choice> {
    let several = settings.services.len() > 1;
    let words = |service: &str, card: &ModelCard| {
        let sees = match card.sees {
            Some(true) => ", can see",
            Some(false) => ", cannot see",
            None => "",
        };
        let bytes = card.bytes.map(|bytes| format!(", {}", size(bytes))).unwrap_or_default();
        if several {
            format!("{} on {}{sees}{bytes}", card.model, label(service))
        } else {
            format!("{}{sees}{bytes}", card.model)
        }
    };
    let mut options: Vec<Choice> = Vec::new();
    for (service, models) in &asked.models {
        for card in models.iter().flatten() {
            let choice = ModelChoice { service: service.clone(), model: card.model.clone() };
            options.push(Choice { key: key_of(&choice), words: words(service, card) });
        }
    }
    // What has been chosen stays in the list, even if its service is not there at the moment.
    let chosen = [Some(&set.decide), set.see.as_ref(), set.think.as_ref(), set.search.as_ref()];
    for choice in chosen.into_iter().flatten().filter(|choice| !choice.model.is_empty()) {
        let key = key_of(choice);
        if !options.iter().any(|option| option.key == key) {
            options.push(Choice { key, words: format!("{} on {}", choice.model, label(&choice.service)) });
        }
    }
    options
}

fn note_of(asked: &Asked, choice: &ModelChoice) -> String {
    let models = asked.models.get(&choice.service).and_then(|models| models.as_ref().ok());
    let card = models.and_then(|models| models.iter().find(|card| card.model == choice.model));
    match (models, card) {
        (Some(_), None) => format!("{} does not have this model at the moment.", label(&choice.service)),
        (_, Some(card)) => card.note.clone().unwrap_or_default(),
        _ => String::new(),
    }
}

fn jobs(set: &ModelSet, options: &[Choice]) -> Vec<Job> {
    let job = |key, title, note, chosen: Option<&ModelChoice>, without: &str| Job {
        key,
        title,
        note,
        options: std::iter::once(Choice { key: String::new(), words: without.to_owned() })
            .chain(options.iter().cloned())
            .collect(),
        chosen: chosen.map(key_of).unwrap_or_default(),
    };
    vec![
        job(
            "see",
            "Looks at pictures",
            "Only needed if the model above cannot see.",
            set.see.as_ref(),
            "The same as above",
        ),
        job(
            "think",
            "Helps when the first one is stuck",
            "Is asked seldom, and writes the notebooks. It may be slow and clever.",
            set.think.as_ref(),
            "The same as above",
        ),
        job(
            "search",
            "Finds things in the journals by their meaning",
            "A small model for embeddings. Without one the journals are searched by words.",
            set.search.as_ref(),
            "Search by words",
        ),
    ]
}

fn place(name: &str, service: &ModelService, keys: &[String], asked: &Asked) -> Service {
    let has_key = keys.iter().any(|key| key == name);
    let locked = service.provider != Provider::Ollama;
    let (state, trouble) = match asked.models.get(name) {
        Some(Ok(models)) => (counted(models.len(), "model", "models"), false),
        Some(Err(why)) => (why.clone(), true),
        None => ("Looking for its models…".into(), false),
    };
    Service {
        key: name.to_owned(),
        label: label(name).to_owned(),
        provider: provider(service.provider),
        address: if service.address.is_empty() {
            usual_address(service.provider).into()
        } else {
            service.address.clone()
        },
        locked,
        has_key,
        state,
        trouble,
    }
}

/// The service that is there from the beginning has the name of a key in a file.
fn label(service: &str) -> &str {
    if service == "ollama" { "Ollama" } else { service }
}

fn provider(provider: Provider) -> &'static str {
    match provider {
        Provider::Ollama => "Ollama",
        Provider::OpenAi => "Speaks like OpenAI",
        Provider::Anthropic => "Anthropic",
        Provider::Gemini => "Google Gemini",
    }
}

fn usual_address(provider: Provider) -> &'static str {
    match provider {
        Provider::Ollama => "On this computer",
        Provider::OpenAi => "api.openai.com",
        Provider::Anthropic => "api.anthropic.com",
        Provider::Gemini => "generativelanguage.googleapis.com",
    }
}

/// Gives a job to a model. An empty `key` takes it away.
pub fn give(settings: &mut Settings, set: &str, job: &str, key: &str) {
    let name = set_of(settings, set).to_owned();
    let choice = choice_of(key);
    let place = settings.models.entry(name.clone()).or_default();
    match job {
        "decide" => place.decide = choice.unwrap_or_default(),
        "see" => place.see = choice,
        "think" => place.think = choice,
        "search" => place.search = choice,
        _ => {}
    }
    if settings.usual_models.is_empty() {
        settings.usual_models = name;
    }
}

/// Adds a set that begins like the one that is looked at. Says what it is called.
pub fn add_set(settings: &mut Settings, like: &str, name: &str) -> Option<String> {
    let name = name.trim();
    if name.is_empty() || settings.models.contains_key(name) {
        return None;
    }
    let like = settings.models.get(set_of(settings, like)).cloned().unwrap_or_default();
    settings.models.insert(name.to_owned(), like);
    Some(name.to_owned())
}

/// Removes a set, but not the usual one.
pub fn remove_set(settings: &mut Settings, name: &str) {
    if settings.usual_models != name {
        settings.models.remove(name);
    }
}

/// Adds a service, or says what is wrong with it.
pub fn add_service(
    settings: &mut Settings,
    name: &str,
    kind: &str,
    address: &str,
) -> Result<(), &'static str> {
    let (name, address) = (name.trim(), address.trim());
    if name.is_empty() {
        return Err("The service needs a name.");
    }
    if name.contains('/') {
        return Err("The name must not contain a stroke.");
    }
    if settings.services.contains_key(name) {
        return Err("There is a service with this name already.");
    }
    if !address.is_empty() && !address.starts_with("http://") && !address.starts_with("https://") {
        return Err("The address begins with http:// or https://.");
    }
    let provider = match kind {
        "ollama" => Provider::Ollama,
        "anthropic" => Provider::Anthropic,
        "gemini" => Provider::Gemini,
        _ => Provider::OpenAi,
    };
    settings.services.insert(name.to_owned(), ModelService { provider, address: address.to_owned() });
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn asked() -> Asked {
        let card = |model: &str| ModelCard {
            model: model.into(),
            sees: Some(true),
            bytes: Some(6_100_000_000),
            note: None,
        };
        let models = BTreeMap::from([("ollama".to_owned(), Ok(vec![card("small:4b"), card("large:8b")]))]);
        Asked { models, ..Asked::default() }
    }

    #[test]
    fn choosing_the_first_model_is_enough() {
        let mut settings = Settings::default();
        give(&mut settings, "", "decide", "ollama/large:8b");
        assert_eq!(settings.usual_models, FIRST_SET);
        let models = models(&settings, &[], &asked());
        assert_eq!(models.decide, "ollama/large:8b");
        assert_eq!(models.options[1].words, "large:8b, can see, 6.1 GB");
        assert!(models.jobs.iter().all(|job| job.chosen.is_empty()));
    }

    #[test]
    fn a_model_that_is_gone_stays_chosen_and_says_so() {
        let mut settings = Settings::default();
        give(&mut settings, "", "decide", "ollama/gone");
        let models = models(&settings, &[], &asked());
        assert_eq!(models.options.last().unwrap().key, "ollama/gone");
        assert_eq!(models.words, "Ollama does not have this model at the moment.");
    }

    #[test]
    fn without_any_model_there_is_advice() {
        let nobody = BTreeMap::from([("ollama".to_owned(), Err("Ollama does not answer.".to_owned()))]);
        let asked = Asked { models: nobody, ..Asked::default() };
        assert!(models(&Settings::default(), &[], &asked).advice.contains("ollama.com"));
        assert_eq!(models(&Settings::default(), &[], &Asked::default()).advice, "", "nobody has looked yet");
    }

    #[test]
    fn a_service_is_only_added_if_it_can_work() {
        let mut settings = Settings::default();
        assert!(add_service(&mut settings, "", "openai", "").is_err());
        assert!(add_service(&mut settings, "ollama", "openai", "").is_err());
        assert!(add_service(&mut settings, "a/b", "openai", "").is_err());
        assert!(add_service(&mut settings, "Attic", "ollama", "attic:11434").is_err());
        assert!(add_service(&mut settings, " Attic ", "ollama", "http://attic:11434").is_ok());
        assert_eq!(settings.services["Attic"].provider, Provider::Ollama);
    }

    #[test]
    fn the_usual_set_cannot_be_removed() {
        let mut settings = Settings::default();
        give(&mut settings, "", "decide", "ollama/large:8b");
        let clever = add_set(&mut settings, "", "Clever").unwrap();
        assert_eq!(add_set(&mut settings, "", "Clever"), None);
        assert_eq!(settings.models[&clever].decide.model, "large:8b", "it begins like the usual one");
        remove_set(&mut settings, FIRST_SET);
        remove_set(&mut settings, "Clever");
        assert_eq!(settings.models.len(), 1);
    }
}
