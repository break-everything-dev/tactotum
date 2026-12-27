//! Settings, models and keys.

use std::path::Path;

use serde_json::Value;
use tactotum_core::settings::{ModelChoice, Settings};
use tactotum_core::text::plain;
use tactotum_protocol::{Reply, Request, SettingsCard};

use super::{Desk, Done, ask_secret, edit, strange};
use crate::arguments::{Key, Models, Role};
use crate::client::Trouble;
use crate::show;

impl Desk {
    async fn settings_card(&mut self) -> Result<SettingsCard, Trouble> {
        match self.client.ask(Request::Settings).await? {
            Reply::Settings(card) => Ok(*card),
            _ => Err(strange()),
        }
    }

    pub async fn settings(&mut self, key: Option<String>, value: Option<String>, open: bool) -> Done {
        let card = self.settings_card().await?;
        if open {
            // The folder with the tasks lies beside the file.
            let folder = Path::new(&card.tasks_folder).parent().map(Path::to_owned).unwrap_or_default();
            return edit(&folder.join("settings.toml"));
        }
        let all = serde_json::to_value(&card.settings).map_err(|_| strange())?;
        let Some(key) = key else {
            if self.json {
                show::json(&card);
            } else {
                let mut rows = Vec::new();
                flatten("", &all, &mut rows);
                show::table(&rows);
            }
            return Ok(());
        };
        let Some(value) = value else {
            let found = key.split('.').try_fold(&all, |at, name| at.get(name));
            let found = found.ok_or_else(|| no_such_setting(&key))?;
            if self.json {
                show::json(found);
            } else {
                show::line(said(found));
            }
            return Ok(());
        };
        let changed = changed(all, &key, &value)?;
        self.just_do(Request::SaveSettings(Box::new(changed)), format!("{key} is {value} now.")).await
    }

    pub async fn models(&mut self, command: Option<Models>) -> Done {
        match command {
            None => self.list_models().await,
            Some(Models::Try { service, model }) => {
                let choice = ModelChoice { service, model };
                let Reply::Tried { millis, sees } = self.client.ask(Request::TryModel(choice)).await? else {
                    return Err(strange());
                };
                if self.json {
                    show::json(&serde_json::json!({ "millis": millis, "sees": sees }));
                } else {
                    let eyes =
                        if sees { "It understands pictures." } else { "It does not understand pictures." };
                    show::line(format!(
                        "It has answered after {:.1} seconds. {eyes}",
                        millis as f64 / 1000.0
                    ));
                }
                Ok(())
            }
            Some(Models::Choose { service, model, role, set }) => {
                let mut settings = self.settings_card().await?.settings;
                if !settings.services.contains_key(&service) {
                    let known: Vec<&str> = settings.services.keys().map(String::as_str).collect();
                    let what =
                        format!("There is no service “{}”, only {}.", plain(&service, 60), known.join(", "));
                    return Err(Trouble::new(what, "Add it with “tactotum settings --edit”."));
                }
                let choice = ModelChoice { service, model };
                let said = format!("{} is used from now on.", plain(&choice.model, 80));
                let models = settings.models.entry(set.clone()).or_default();
                match role {
                    Role::Decide => models.decide = choice,
                    Role::See => models.see = Some(choice),
                    Role::Think => models.think = Some(choice),
                    Role::Search => models.search = Some(choice),
                }
                if settings.usual_models.is_empty() {
                    settings.usual_models = set;
                }
                self.just_do(Request::SaveSettings(Box::new(settings)), said).await
            }
        }
    }

    async fn list_models(&mut self) -> Done {
        let services: Vec<String> = self.settings_card().await?.settings.services.into_keys().collect();
        let mut all = serde_json::Map::new();
        for service in services {
            let answer = self.client.ask(Request::Models { service: service.clone() }).await;
            if self.json {
                let answer = match answer {
                    Ok(Reply::Models(models)) => serde_json::to_value(models).unwrap_or_default(),
                    _ => Value::Null,
                };
                all.insert(service, answer);
                continue;
            }
            show::line(format!("{service}:"));
            match answer {
                Ok(Reply::Models(models)) => {
                    let rows = models.iter().map(|card| {
                        let eyes = if card.sees == Some(true) { "understands pictures" } else { "" };
                        let size = card.bytes.map(show::how_large).unwrap_or_default();
                        let note = card.note.clone().unwrap_or_default();
                        vec![format!("  {}", plain(&card.model, 80)), size, eyes.to_owned(), note]
                    });
                    show::table(&rows.collect::<Vec<_>>());
                }
                Ok(_) => return Err(strange()),
                Err(trouble) => show::line(format!("  {trouble}")),
            }
        }
        if self.json {
            show::json(&all);
        }
        Ok(())
    }

    pub async fn key(&mut self, command: Key) -> Done {
        match command {
            Key::Set { service } => {
                let key = ask_secret(&format!("The key for {service}: "))?;
                self.just_do(Request::SetKey { service, key }, "It is in your keyring now.").await
            }
            Key::Forget { service } => self.just_do(Request::ForgetKey { service }, "Forgotten.").await,
        }
    }
}

fn no_such_setting(key: &str) -> Trouble {
    Trouble::new(format!("There is no setting “{}”.", plain(key, 60)), "“tactotum settings” lists them.")
}

/// Changes one setting. The value is taken as JSON if it is some, and as text otherwise.
fn changed(mut all: Value, key: &str, value: &str) -> Result<Settings, Trouble> {
    let new = serde_json::from_str(value).unwrap_or_else(|_| Value::String(value.to_owned()));
    // Lists can be typed without brackets.
    let (path, name) = key.rsplit_once('.').unwrap_or(("", key));
    let parent =
        path.split('.').filter(|name| !name.is_empty()).try_fold(&mut all, |at, name| at.get_mut(name));
    let parent = parent.and_then(Value::as_object_mut).ok_or_else(|| no_such_setting(key))?;
    let old = parent.get(name).ok_or_else(|| no_such_setting(key))?;
    let new = match (old, new) {
        (Value::Array(_), Value::String(text)) => {
            text.split(',').map(str::trim).filter(|part| !part.is_empty()).map(Value::from).collect()
        }
        (Value::String(_), Value::Number(number)) => Value::String(number.to_string()),
        (Value::Bool(_), Value::String(word)) if word == "yes" || word == "on" => Value::Bool(true),
        (Value::Bool(_), Value::String(word)) if word == "no" || word == "off" => Value::Bool(false),
        (_, new) => new,
    };
    parent.insert(name.to_owned(), new);
    serde_json::from_value(all).map_err(|error| {
        Trouble::new(
            format!("“{}” does not fit {key}: {error}.", plain(value, 60)),
            "“tactotum settings” shows what it is now.",
        )
    })
}

fn flatten(path: &str, value: &Value, rows: &mut Vec<Vec<String>>) {
    match value {
        Value::Object(fields) if !fields.is_empty() => {
            for (name, value) in fields {
                let path = if path.is_empty() { name.clone() } else { format!("{path}.{name}") };
                flatten(&path, value, rows);
            }
        }
        value => rows.push(vec![path.to_owned(), said(value)]),
    }
}

fn said(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        Value::Array(parts) => parts.iter().map(said).collect::<Vec<_>>().join(", "),
        Value::Object(fields) if fields.is_empty() => String::new(),
        value => value.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(key: &str, value: &str) -> Result<Settings, Trouble> {
        changed(serde_json::to_value(Settings::default()).unwrap(), key, value)
    }

    #[test]
    fn settings_are_changed_as_people_type_them() {
        assert_eq!(change("keep_days", "7").unwrap().keep_days, 7);
        assert!(change("keep_dark", "yes").unwrap().keep_dark);
        assert_eq!(change("out_of_bounds", "a.b, c.d").unwrap().out_of_bounds, ["a.b", "c.d"]);
        assert_eq!(
            change("services.ollama.address", "http://localhost:1").unwrap().services["ollama"].address,
            "http://localhost:1"
        );
        assert_eq!(change("usual_models", "4").unwrap().usual_models, "4");
    }

    #[test]
    fn what_does_not_fit_is_refused() {
        for (key, value) in
            [("keep_days", "many"), ("theme", "pink"), ("mood", "cosy"), ("a.b", "c"), ("keep_days", "-1")]
        {
            assert!(change(key, value).is_err(), "{key} {value}");
        }
    }
}
