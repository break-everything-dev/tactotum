//! What the lines above the instructions of a task mean.

use tactotum_core::phone::PhoneId;
use tactotum_core::task::{Allowed, Memory, Task, TaskId, WhenInUse};
use tactotum_core::text::plain;

use super::document::Document;

/// Lines that we understand, in the order in which they are written.
const NAMES: [&str; 11] =
    ["title", "when", "enabled", "phone", "memory", "may", "apps", "in use", "minutes", "film", "models"];

/// A task in which everything is as usual.
pub fn blank(id: &TaskId) -> Task {
    Task {
        id: id.clone(),
        title: title_from(&id.0),
        instructions: String::new(),
        when: String::new(),
        enabled: true,
        phone: None,
        memory: Memory::Off,
        allowed: Allowed::default(),
        in_use: WhenInUse::Wait,
        minutes: 10,
        film: true,
        models: None,
    }
}

/// `evening-lights` is called "Evening lights" unless its file says otherwise.
fn title_from(name: &str) -> String {
    let words = name.replace(['-', '_'], " ");
    let mut letters = words.trim().chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

/// Reads a task, and says what is wrong with it.
pub fn read(id: &TaskId, document: &Document) -> (Task, Option<String>) {
    let mut task = blank(id);
    let mut problem = None;
    document.body().clone_into(&mut task.instructions);
    if document.unclosed {
        problem = Some(
            "The lines at the top begin with “---”, but there is no second “---” below them.".to_owned(),
        );
    } else if let Some(line) = document.nonsense() {
        problem = Some(format!("“{}” is not a line like “when: every day at 9”.", plain(line, 60)));
    } else if task.instructions.is_empty() {
        problem = Some("There are no instructions below the lines at the top.".to_owned());
    }
    let mut seen = Vec::new();
    for (name, value) in document.entries() {
        if seen.contains(&name) && NAMES.contains(&name) {
            problem.get_or_insert_with(|| format!("“{name}” is there twice."));
        }
        seen.push(name);
        if let Err(why) = read_one(&mut task, name, value) {
            problem.get_or_insert(why);
        }
    }
    (task, problem)
}

/// An empty value means that it is as usual.
fn read_one(task: &mut Task, name: &str, value: &str) -> Result<(), String> {
    if value.is_empty() {
        return Ok(());
    }
    match name {
        "title" => value.clone_into(&mut task.title),
        "when" => value.clone_into(&mut task.when),
        "enabled" => task.enabled = yes_or_no(name, value)?,
        "phone" => task.phone = Some(PhoneId(value.to_owned())),
        "memory" => {
            task.memory = match value.to_lowercase().as_str() {
                "off" | "no" | "none" | "false" => Memory::Off,
                "own" | "yes" | "on" | "true" => Memory::Own,
                _ if crate::files::is_name(value) => Memory::Shared(value.to_owned()),
                _ => return Err(format!("“{}” cannot be the name of a notebook.", plain(value, 60))),
            }
        }
        "may" => {
            for deed in list(value) {
                match deed.to_lowercase().as_str() {
                    "send" => task.allowed.send = true,
                    "delete" => task.allowed.delete = true,
                    _ => {
                        let deed = plain(&deed, 60);
                        return Err(format!("“{deed}” cannot be allowed. “may” takes “send” and “delete”."));
                    }
                }
            }
        }
        "apps" => task.allowed.apps = list(value),
        "in use" => {
            task.in_use = match value.to_lowercase().as_str() {
                "wait" => WhenInUse::Wait,
                "skip" => WhenInUse::Skip,
                "run" => WhenInUse::Run,
                _ => {
                    return Err(format!("“in use: {}” should be “wait”, “skip” or “run”.", plain(value, 60)));
                }
            }
        }
        "minutes" => {
            let minutes = value.parse().ok().filter(|minutes| (1..=600).contains(minutes));
            task.minutes = minutes.ok_or_else(|| {
                format!("“minutes: {}” should be a number from 1 to 600.", plain(value, 60))
            })?;
        }
        "film" => task.film = yes_or_no(name, value)?,
        "models" => task.models = Some(value.to_owned()),
        // Somebody else's business.
        _ => {}
    }
    Ok(())
}

fn yes_or_no(name: &str, value: &str) -> Result<bool, String> {
    match value.to_lowercase().as_str() {
        "yes" | "true" | "on" => Ok(true),
        "no" | "false" | "off" => Ok(false),
        _ => Err(format!("“{name}: {}” should be “yes” or “no”.", plain(value, 60))),
    }
}

/// `a, b` or `[a, b]`
fn list(value: &str) -> Vec<String> {
    let inside = value.strip_prefix('[').and_then(|value| value.strip_suffix(']')).unwrap_or(value);
    let parts = inside.split(',').map(|part| part.trim().trim_matches(['"', '\'']).to_owned());
    parts.filter(|part| !part.is_empty()).collect()
}

/// Writes what differs from before.
pub fn write(document: &mut Document, before: &Task, after: &Task) {
    let usual = blank(&after.id);
    for name in NAMES {
        let value = value_of(name, after);
        if value != value_of(name, before) {
            let as_usual = value == value_of(name, &usual);
            document.set(name, value.filter(|_| !as_usual).as_deref());
        }
    }
    if after.instructions.trim() != before.instructions {
        document.set_body(&after.instructions);
    }
}

fn value_of(name: &str, task: &Task) -> Option<String> {
    let yes = |yes| Some(if yes { "yes" } else { "no" }.to_owned());
    // One line without control characters, or nothing.
    let line = |text: &str| Some(plain(text, 1000)).filter(|text| !text.is_empty());
    match name {
        "title" => line(&task.title),
        "when" => line(&task.when),
        "enabled" => yes(task.enabled),
        "phone" => task.phone.as_ref().and_then(|phone| line(&phone.0)),
        "memory" => match &task.memory {
            Memory::Off => line("off"),
            Memory::Own => line("own"),
            Memory::Shared(name) => line(name),
        },
        "may" => {
            let may = [(task.allowed.send, "send"), (task.allowed.delete, "delete")];
            line(&may.iter().filter(|(may, _)| *may).map(|(_, what)| *what).collect::<Vec<_>>().join(", "))
        }
        "apps" => line(&task.allowed.apps.join(", ")),
        "in use" => line(match task.in_use {
            WhenInUse::Wait => "wait",
            WhenInUse::Skip => "skip",
            WhenInUse::Run => "run",
        }),
        "minutes" => Some(task.minutes.to_string()),
        "film" => yes(task.film),
        "models" => task.models.as_deref().and_then(line),
        _ => None,
    }
}
