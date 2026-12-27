//! The tools.

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use tactotum_core::gesture::{Direction, Gesture, Key, Target};
use tactotum_core::run::{Outcome as Ended, RunId};
use tactotum_core::screen::Point;
use tactotum_core::task::{Memory, Task, WhenInUse};
use tactotum_core::text::plain;
use tactotum_protocol::{News, Reply, Request, RunCard, just_once};

use super::phone::{Hands, Outcome, say, text, thing};
use crate::client::Client;
use crate::commands::{find_task, strange};
use crate::show;

/// The tools as a client wants to see them, always in the same order.
pub fn list() -> Vec<Value> {
    // A test sees to it that this is what it should be.
    serde_json::from_str(include_str!("tools.json")).unwrap_or_default()
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct OnlyPhone {
    phone: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Look {
    phone: Option<String>,
    #[serde(default)]
    picture: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Tap {
    phone: Option<String>,
    on: Option<u32>,
    x: Option<i32>,
    y: Option<i32>,
    #[serde(default)]
    how: How,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum How {
    #[default]
    Once,
    Twice,
    Hold,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Write {
    phone: Option<String>,
    text: String,
    on: Option<u32>,
    #[serde(default)]
    add: bool,
    #[serde(default)]
    enter: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Scroll {
    phone: Option<String>,
    direction: Direction,
    on: Option<u32>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Press {
    phone: Option<String>,
    key: Key,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Open {
    phone: Option<String>,
    app: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Do {
    phone: Option<String>,
    instructions: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RunTask {
    task: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Nothing {}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Add {
    instructions: String,
    #[serde(default)]
    when: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    remember: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Next {
    days: Option<u32>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Log {
    run: Option<String>,
}

/// Uses a tool. `None`: there is none of this name.
pub async fn call(hands: &Hands, name: &str, arguments: &Value) -> Option<Outcome> {
    Some(match name {
        "phone_screen" => screen(hands, arguments).await,
        "phone_tap" => tap(hands, arguments).await,
        "phone_write" => write(hands, arguments).await,
        "phone_scroll" => scroll(hands, arguments).await,
        "phone_press" => press(hands, arguments).await,
        "phone_open" => open(hands, arguments).await,
        "phone_apps" => apps(hands, arguments).await,
        "phone_wake" => wake(hands, arguments).await,
        "phone_lock" => lock(hands, arguments).await,
        "do_task" => do_task(hands, arguments).await,
        "run_task" => run_task(hands, arguments).await,
        "list_tasks" => list_tasks(hands, arguments).await,
        "add_task" => add_task(hands, arguments).await,
        "next" => next(hands, arguments).await,
        "run_log" => run_log(hands, arguments).await,
        _ => return None,
    })
}

fn read<T: DeserializeOwned>(arguments: &Value) -> Result<T, String> {
    serde_json::from_value(arguments.clone()).map_err(|error| format!("The arguments do not fit: {error}."))
}

async fn screen(hands: &Hands, arguments: &Value) -> Outcome {
    let Look { phone, picture } = read(arguments)?;
    let phone = hands.phone(phone.as_deref()).await?;
    hands.look(&phone, picture).await
}

async fn tap(hands: &Hands, arguments: &Value) -> Outcome {
    let Tap { phone, on, x, y, how } = read(arguments)?;
    let phone = hands.phone(phone.as_deref()).await?;
    let target = match (on, x, y) {
        (Some(number), None, None) => thing(number),
        (None, Some(x), Some(y)) => {
            let Reply::Presence(presence) = hands.ask(Request::Presence { phone: phone.clone() }).await?
            else {
                return Err(say(&strange()));
            };
            let place = |value: i32, size: i32| (value.clamp(0, 999) * size) / 1000;
            Target::Point(Point { x: place(x, presence.size.width), y: place(y, presence.size.height) })
        }
        _ => return Err("Give either a number (on) or a place (x and y).".to_owned()),
    };
    let gesture = match how {
        How::Once => Gesture::Tap(target),
        How::Twice => Gesture::DoubleTap(target),
        How::Hold => Gesture::Hold(target),
    };
    hands.touch(&phone, gesture).await
}

async fn write(hands: &Hands, arguments: &Value) -> Outcome {
    let Write { phone, text, on, add, enter } = read(arguments)?;
    let phone = hands.phone(phone.as_deref()).await?;
    let written = hands.touch(&phone, Gesture::Write { target: on.map(thing), text, replace: !add }).await?;
    if enter { hands.touch(&phone, Gesture::Press(Key::Enter)).await } else { Ok(written) }
}

async fn scroll(hands: &Hands, arguments: &Value) -> Outcome {
    let Scroll { phone, direction, on } = read(arguments)?;
    let phone = hands.phone(phone.as_deref()).await?;
    hands.touch(&phone, Gesture::Scroll { target: on.map(thing), direction }).await
}

async fn press(hands: &Hands, arguments: &Value) -> Outcome {
    let Press { phone, key } = read(arguments)?;
    let phone = hands.phone(phone.as_deref()).await?;
    hands.touch(&phone, Gesture::Press(key)).await
}

async fn open(hands: &Hands, arguments: &Value) -> Outcome {
    let Open { phone, app } = read(arguments)?;
    let phone = hands.phone(phone.as_deref()).await?;
    let Reply::Apps(cards) = hands.ask(Request::Apps { phone: phone.clone() }).await? else {
        return Err(say(&strange()));
    };
    let wanted = app.trim().to_lowercase();
    let fits = |card: &&tactotum_protocol::AppCard| {
        card.app.package == app || card.app.label.to_lowercase() == wanted
    };
    let card = cards
        .iter()
        .find(fits)
        .ok_or_else(|| format!("There is no app called “{}”. phone_apps lists them.", plain(&app, 60)))?;
    hands.touch(&phone, Gesture::Open { package: card.app.package.clone() }).await
}

async fn apps(hands: &Hands, arguments: &Value) -> Outcome {
    let OnlyPhone { phone } = read(arguments)?;
    let phone = hands.phone(phone.as_deref()).await?;
    let Reply::Apps(cards) = hands.ask(Request::Apps { phone }).await? else { return Err(say(&strange())) };
    let lines = cards.iter().map(|card| {
        let bounds = if card.out_of_bounds.is_some() { ", out of bounds" } else { "" };
        format!("- {} ({}){bounds}", plain(&card.app.label, 60), plain(&card.app.package, 120))
    });
    Ok(text(lines.collect::<Vec<_>>().join("\n")))
}

async fn wake(hands: &Hands, arguments: &Value) -> Outcome {
    let OnlyPhone { phone } = read(arguments)?;
    let phone = hands.phone(phone.as_deref()).await?;
    hands.wake(&phone).await
}

async fn lock(hands: &Hands, arguments: &Value) -> Outcome {
    let OnlyPhone { phone } = read(arguments)?;
    let phone = hands.phone(phone.as_deref()).await?;
    hands.lock(&phone).await
}

async fn do_task(hands: &Hands, arguments: &Value) -> Outcome {
    let Do { phone, instructions } = read(arguments)?;
    let phone = hands.phone(phone.as_deref()).await?;
    until_done(Request::Do { task: just_once(&instructions, Some(phone)) }).await
}

async fn run_task(hands: &Hands, arguments: &Value) -> Outcome {
    let RunTask { task } = read(arguments)?;
    let Reply::Tasks(tasks) = hands.ask(Request::Tasks).await? else { return Err(say(&strange())) };
    let task = find_task(&tasks, &task).map_err(|trouble| say(&trouble))?.task.id;
    until_done(Request::RunNow { task }).await
}

/// Begins a run and waits until it is over. If nobody waits any more, the run is stopped.
async fn until_done(request: Request) -> Outcome {
    let run = async {
        let mut client = Client::call_or_start().await?;
        client.ask(Request::Subscribe).await?;
        let Reply::Started(run) = client.ask(request).await? else { return Err(strange()) };
        let mut stopping = Stopping(Some(run.clone()));
        loop {
            if let News::Ended(ended) = client.next_news().await?
                && ended.id == run
            {
                stopping.0 = None;
                break;
            }
        }
        match client.ask(Request::Run { run }).await? {
            Reply::Run(card) => Ok(card),
            _ => Err(strange()),
        }
    };
    let card = run.await.map_err(|trouble| say(&trouble))?;
    let said = in_words(&card);
    if matches!(card.run.outcome, Some(Ended::Done(_))) { Ok(text(said)) } else { Err(said) }
}

/// Stops a run if whoever has wanted it does not wait for it any more.
struct Stopping(Option<RunId>);

impl Drop for Stopping {
    fn drop(&mut self) {
        if let Some(run) = self.0.take() {
            tokio::spawn(async move { Client::call().await?.ask(Request::Stop { run }).await });
        }
    }
}

fn in_words(card: &RunCard) -> String {
    let (word, why) = show::outcome(card.run.outcome.as_ref());
    let mut lines = vec![format!("{} ({}): {word}. {why}", plain(&card.run.title, 80), card.run.id.0)];
    lines.extend(card.steps.iter().map(show::step));
    lines.join("\n")
}

async fn list_tasks(hands: &Hands, arguments: &Value) -> Outcome {
    let Nothing {} = read(arguments)?;
    let Reply::Tasks(cards) = hands.ask(Request::Tasks).await? else { return Err(say(&strange())) };
    if cards.is_empty() {
        return Ok(text("There are no tasks yet."));
    }
    let lines = cards.iter().map(|card| {
        let when = match (&card.reading.problem, card.reading.next.first()) {
            (Some(problem), _) => format!("not in force: {problem}"),
            _ if !card.task.enabled => "switched off".to_owned(),
            (None, Some(next)) => format!("{}, next {}", card.reading.plain, show::when(*next)),
            (None, None) => "only when it is started".to_owned(),
        };
        format!(
            "- {}: {} ({when})\n  {}",
            card.task.id.0,
            plain(&card.task.title, 80),
            plain(&card.task.instructions, 300)
        )
    });
    Ok(text(lines.collect::<Vec<_>>().join("\n")))
}

async fn add_task(hands: &Hands, arguments: &Value) -> Outcome {
    let Add { instructions, when, title, remember } = read(arguments)?;
    let memory = if remember { Memory::Own } else { Memory::Off };
    let task = Task { when, title, memory, in_use: WhenInUse::Wait, ..just_once(&instructions, None) };
    let Reply::Task(card) = hands.ask(Request::SaveTask(task)).await? else { return Err(say(&strange())) };
    let mut said = format!("Added as {}.", card.task.id.0);
    if let Some(next) = card.reading.next.first() {
        said = format!("{said} {}. Next: {}.", card.reading.plain, show::when(*next));
    }
    for note in &card.reading.notes {
        said.push(' ');
        said.push_str(note);
    }
    Ok(text(said))
}

async fn next(hands: &Hands, arguments: &Value) -> Outcome {
    let Next { days } = read(arguments)?;
    let days = days.unwrap_or(7).clamp(1, 366);
    let Reply::Upcoming(due) = hands.ask(Request::Upcoming { days }).await? else {
        return Err(say(&strange()));
    };
    if due.is_empty() {
        return Ok(text(format!("Nothing is due within {days} days.")));
    }
    let lines = due.iter().take(100).map(|due| format!("- {}", show::due_row(due).join("  ").trim_end()));
    Ok(text(lines.collect::<Vec<_>>().join("\n")))
}

async fn run_log(hands: &Hands, arguments: &Value) -> Outcome {
    let Log { run } = read(arguments)?;
    if let Some(run) = run {
        let Reply::Run(card) = hands.ask(Request::Run { run: RunId(run) }).await? else {
            return Err(say(&strange()));
        };
        return Ok(text(in_words(&card)));
    }
    let Reply::Runs(runs) = hands.ask(Request::Runs { task: None, limit: 10, before: None }).await? else {
        return Err(say(&strange()));
    };
    if runs.is_empty() {
        return Ok(text("Nothing has run yet."));
    }
    let lines = runs.iter().map(|run| format!("- {}", show::run_row(run).join("  ").trim_end()));
    Ok(text(lines.collect::<Vec<_>>().join("\n")))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[tokio::test]
    async fn every_tool_that_is_offered_is_there_and_says_what_does_not_fit() {
        let hands = Hands::new(false, false);
        assert_eq!(list().len(), 15);
        for tool in list() {
            assert!(tool["description"].is_string() && tool["inputSchema"]["additionalProperties"] == false);
            let name = tool["name"].as_str().unwrap();
            assert!(name.chars().all(|letter| letter.is_ascii_lowercase() || letter == '_'), "{name}");
            let why = call(&hands, name, &json!({ "nonsense": 1 })).await.unwrap().unwrap_err();
            assert!(why.contains("nonsense"), "{name}: {why}");
        }
        assert!(call(&hands, "phone_pay", &json!({})).await.is_none());
    }
}
