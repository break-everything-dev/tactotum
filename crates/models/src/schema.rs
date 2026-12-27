//! Compares an answer with the schema that it should follow, and puts small things right.
//!
//! Only as much of JSON schema as our questions use: types, `properties`, `required`, `items`, `enum`, `const` and
//! `anyOf`.

use serde_json::{Map, Value, json};

/// Makes the value fit, or says in a few words what is wrong with it.
pub fn fit(value: &mut Value, schema: &Value) -> Result<(), String> {
    if let Some(choices) = schema.get("anyOf").and_then(Value::as_array) {
        return fit_any(value, choices);
    }
    if let Some(only) = schema.get("const")
        && value != only
    {
        return Err(format!("{value} should be {only}"));
    }
    if let Some(choices) = schema.get("enum").and_then(Value::as_array) {
        return fit_enum(value, choices);
    }
    match schema.get("type").and_then(Value::as_str) {
        Some("object") => fit_object(value, schema),
        Some("array") => {
            if !value.is_array() {
                // One thing instead of a list with one thing in it.
                *value = Value::Array(vec![value.take()]);
            }
            let items = schema.get("items").unwrap_or(&Value::Null);
            let values = value.as_array_mut().ok_or("a list is missing")?;
            let least = schema.get("minItems").and_then(Value::as_u64).unwrap_or_default();
            if (values.len() as u64) < least {
                return Err(format!("the list needs at least {least} of what may be in it"));
            }
            values.iter_mut().try_for_each(|value| fit(value, items))
        }
        Some("string") => {
            if let Value::Number(_) | Value::Bool(_) = value {
                *value = Value::String(value.to_string());
            }
            value.is_string().then_some(()).ok_or_else(|| format!("{value} should be a text"))
        }
        Some("integer") => {
            let number = match &*value {
                Value::String(text) => text.trim_matches(['[', ']', '#', ' ']).parse().ok(),
                _ => value.as_f64(),
            };
            let whole = number.filter(|number| number.is_finite()).map(f64::round);
            *value = json!(whole.ok_or_else(|| format!("{value} should be a number"))? as i64);
            Ok(())
        }
        Some("number") => {
            let number = match &*value {
                Value::String(text) => text.trim().parse().ok(),
                _ => value.as_f64(),
            };
            *value = json!(number.ok_or_else(|| format!("{value} should be a number"))?);
            Ok(())
        }
        Some("boolean") => {
            value.is_boolean().then_some(()).ok_or_else(|| format!("{value} should be true or false"))
        }
        _ => Ok(()),
    }
}

/// The first choice that fits. If none does, the complaint of the one that was meant is the most helpful.
fn fit_any(value: &mut Value, choices: &[Value]) -> Result<(), String> {
    let mut complaint = None;
    for choice in choices {
        let mut copy = value.clone();
        match fit(&mut copy, choice) {
            Ok(()) => {
                *value = copy;
                return Ok(());
            }
            Err(why) if is_meant(value, choice) => complaint = Some(why),
            Err(_) => {}
        }
    }
    Err(complaint.unwrap_or_else(|| format!("{value} is none of the things that are possible")))
}

/// The value has the same constant in the same field as this choice, such as `"act": "tap"`.
fn is_meant(value: &Value, choice: &Value) -> bool {
    let Some(properties) = choice.get("properties").and_then(Value::as_object) else { return false };
    let mut constants = properties.iter().filter_map(|(name, schema)| Some((name, constant(schema)?)));
    constants.any(|(name, constant)| value.get(name) == Some(constant))
}

fn constant(schema: &Value) -> Option<&Value> {
    schema.get("const").or_else(|| match schema.get("enum")?.as_array()?.as_slice() {
        [only] => Some(only),
        _ => None,
    })
}

fn fit_enum(value: &mut Value, choices: &[Value]) -> Result<(), String> {
    if choices.contains(value) {
        return Ok(());
    }
    let same = |choice: &&Value| match (choice.as_str(), value.as_str()) {
        (Some(choice), Some(value)) => choice.eq_ignore_ascii_case(value.trim()),
        _ => false,
    };
    let Some(choice) = choices.iter().find(same) else {
        let choices: Vec<String> = choices.iter().map(ToString::to_string).collect();
        return Err(format!("{value} should be one of {}", choices.join(", ")));
    };
    *value = choice.clone();
    Ok(())
}

fn fit_object(value: &mut Value, schema: &Value) -> Result<(), String> {
    let empty = Map::new();
    let properties = schema.get("properties").and_then(Value::as_object).unwrap_or(&empty);
    let required: Vec<&str> = schema
        .get("required")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let fields = value.as_object_mut().ok_or("an object is missing")?;
    // Services with strict rules have to say `null` for what they leave out.
    fields.retain(|name, value| !value.is_null() && properties.contains_key(name));
    if let Some(name) = required.iter().find(|name| !fields.contains_key(**name)) {
        return Err(format!("“{name}” is missing"));
    }
    for (name, field) in fields.iter_mut() {
        if let Some(schema) = properties.get(name) {
            fit(field, schema).map_err(|why| format!("“{name}”: {why}"))?;
        }
    }
    Ok(())
}

/// The same schema for services that want every field to be there: what may be missing may be `null` instead.
pub fn strict(schema: &Value) -> Value {
    let mut strict = schema.clone();
    match &mut strict {
        Value::Object(fields) => {
            for value in fields.values_mut() {
                *value = self::strict(value);
            }
            let Some(properties) = fields.get("properties").and_then(Value::as_object).cloned() else {
                return strict;
            };
            let required = fields.get("required").and_then(Value::as_array).cloned().unwrap_or_default();
            let names: Vec<Value> = properties.keys().cloned().map(Value::String).collect();
            let nullable = properties.into_iter().map(|(name, schema)| {
                let there = required.iter().any(|required| *required == *name);
                let schema = if there { schema } else { json!({ "anyOf": [schema, { "type": "null" }] }) };
                (name, schema)
            });
            let nullable: Map<String, Value> = nullable.collect();
            fields.insert("properties".into(), Value::Object(nullable));
            fields.insert("required".into(), Value::Array(names));
            fields.insert("additionalProperties".into(), Value::Bool(false));
        }
        Value::Array(values) => {
            for value in values {
                *value = self::strict(value);
            }
        }
        _ => {}
    }
    strict
}

#[cfg(test)]
mod tests {
    use super::*;

    fn schema() -> Value {
        json!({
            "type": "object",
            "properties": {
                "why": { "type": "string" },
                "do": { "type": "array", "items": { "anyOf": [
                    { "type": "object", "properties": { "act": { "const": "tap" }, "on": { "type": "integer" } },
                      "required": ["act", "on"] },
                    { "type": "object", "properties": { "act": { "const": "press" }, "key": { "enum": ["back", "home"] } },
                      "required": ["act", "key"] },
                ] } },
            },
            "required": ["do"],
        })
    }

    #[test]
    fn small_things_are_put_right() {
        for value in [
            json!({ "why": null, "do": [{ "act": "tap", "on": 5 }] }),
            json!({ "do": { "act": "tap", "on": "5" } }),
            json!({ "do": [{ "act": "tap", "on": "[5]", "key": null }], "more": 1 }),
            json!({ "do": [{ "act": "tap", "on": 5.0 }] }),
        ] {
            let mut fitted = value.clone();
            assert_eq!(fit(&mut fitted, &schema()), Ok(()), "{value}");
            assert_eq!(fitted, json!({ "do": [{ "act": "tap", "on": 5 }] }), "{value}");
        }
        let mut shouted = json!({ "do": [{ "act": "press", "key": "Back" }] });
        assert_eq!(fit(&mut shouted, &schema()), Ok(()));
        assert_eq!(shouted["do"][0]["key"], "back");
    }

    #[test]
    fn a_complaint_says_what_is_wrong() {
        let complaint = |mut value: Value| fit(&mut value, &schema()).unwrap_err();
        assert_eq!(complaint(json!({ "why": "no idea" })), "“do” is missing");
        assert_eq!(complaint(json!({ "do": [{ "act": "tap" }] })), "“do”: “on” is missing");
        assert_eq!(
            complaint(json!({ "do": [{ "act": "press", "key": "up" }] })),
            r#"“do”: “key”: "up" should be one of "back", "home""#
        );
        assert!(complaint(json!({ "do": [{ "act": "fly" }] })).contains("none of the things"));
    }

    #[test]
    fn what_may_be_missing_may_be_null_for_strict_services() {
        let strict = strict(&schema());
        assert_eq!(strict["required"], json!(["why", "do"]));
        assert_eq!(strict["additionalProperties"], false);
        assert_eq!(
            strict["properties"]["why"],
            json!({ "anyOf": [{ "type": "string" }, { "type": "null" }] })
        );
        assert_eq!(strict["properties"]["do"]["items"]["anyOf"][0]["additionalProperties"], false);
    }
}
