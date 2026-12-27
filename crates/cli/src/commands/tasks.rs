//! Tasks: what they are and what is in them.

use std::io::Read as _;
use std::path::Path;

use jiff::tz::TimeZone;
use tactotum_core::task::{Allowed, Memory, Task, WhenInUse};
use tactotum_core::text::plain;
use tactotum_protocol::{Reading, Reply, Request, TaskCard, Wish, just_once};

use super::{Desk, Done, agree, confirm, edit, strange};
use crate::arguments::{How, InUse, May, What, YesNo};
use crate::client::Trouble;
use crate::show;

impl Desk {
    pub async fn add(&mut self, instructions: String, what: What) -> Done {
        let instructions = if instructions == "-" {
            let mut text = String::new();
            std::io::stdin().read_to_string(&mut text)?;
            text
        } else {
            instructions
        };
        let mut task = Task { in_use: WhenInUse::Wait, ..just_once(&instructions, None) };
        // Whoever says when, or that there is no schedule (--when ""), has said it.
        if what.when.is_none()
            && let Some(wish) = self.time_in(&instructions, false).await?
        {
            let take = "Take it as the schedule?";
            if self.json || !show::somebody_is_there() || agree(take) {
                (task.instructions, task.when) = (wish.instructions, wish.when);
            }
        }
        self.apply(&mut task, what).await?;
        self.save(task).await
    }

    /// Whether the sentence also says when, and says so on the side. If something is wanted just once, "at 22:30" is the
    /// next time that it is half past ten, and not every day.
    pub async fn time_in(&mut self, sentence: &str, once: bool) -> Result<Option<Wish>, Trouble> {
        let read = Request::ReadWish { text: sentence.to_owned() };
        let Reply::Wish(mut wish) = self.client.ask(read).await? else { return Err(strange()) };
        if wish.when.is_empty() {
            return Ok(None);
        }
        let no_day = wish.reading.notes.iter().any(|note| note.starts_with("No day was given"));
        if let Some(next) = wish.reading.next.first().filter(|_| once && no_day) {
            wish.when = TimeZone::system().to_datetime(*next).strftime("On %-d %B %Y at %H:%M").to_string();
            wish.reading = self.understand(&wish.when).await?.0;
        }
        show::aside(format!("I read a time in it: {}.", wish.reading.plain));
        for note in &wish.reading.notes {
            show::aside(format!("  {note}"));
        }
        Ok(Some(wish))
    }

    pub async fn change(&mut self, task: &str, instructions: Option<String>, what: What) -> Done {
        let mut task = self.task(task).await?.task;
        if let Some(instructions) = instructions {
            task.instructions = instructions;
        }
        self.apply(&mut task, what).await?;
        self.save(task).await
    }

    pub async fn save(&mut self, task: Task) -> Done {
        let Reply::Task(card) = self.client.ask(Request::SaveTask(task)).await? else {
            return Err(strange());
        };
        if self.json {
            show::json(&card);
        } else {
            show::line(format!("“{}” is saved as {}.", card.task.title, card.task.id.0));
            show::reading(&card.reading);
        }
        Ok(())
    }

    /// Puts what was typed into a task.
    async fn apply(&mut self, task: &mut Task, what: What) -> Done {
        if let Some(when) = what.when {
            task.when = self.in_our_words(when).await?;
        }
        if let Some(title) = what.title {
            task.title = title;
        }
        if let Some(memory) = what.memory {
            task.memory = match memory.to_lowercase().as_str() {
                "off" | "no" | "none" => Memory::Off,
                "own" | "yes" => Memory::Own,
                _ => Memory::Shared(memory),
            };
        }
        if let Some(in_use) = what.in_use {
            task.in_use = match in_use {
                InUse::Wait => WhenInUse::Wait,
                InUse::Skip => WhenInUse::Skip,
                InUse::Run => WhenInUse::Run,
            };
        }
        self.apply_how(task, what.how).await
    }

    pub async fn apply_how(&mut self, task: &mut Task, how: How) -> Done {
        if let Some(phone) = how.phone {
            task.phone = Some(self.phone(Some(&phone)).await?);
        }
        if let Some(may) = how.may {
            let apps = std::mem::take(&mut task.allowed.apps);
            task.allowed =
                Allowed { send: may.contains(&May::Send), delete: may.contains(&May::Delete), apps };
        }
        if let Some(apps) = how.apps {
            task.allowed.apps = apps.into_iter().filter(|app| !app.is_empty()).collect();
        }
        if let Some(minutes) = how.minutes {
            task.minutes = minutes;
        }
        if let Some(film) = how.film {
            task.film = film == YesNo::Yes;
        }
        if let Some(models) = how.models {
            task.models = Some(models).filter(|models| !models.is_empty());
        }
        Ok(())
    }

    pub async fn list(&mut self) -> Done {
        let cards = self.tasks().await?;
        if self.json {
            show::json(&cards);
            return Ok(());
        }
        self.greet().await?;
        if cards.is_empty() {
            show::line("There are no tasks yet. Add one:");
            show::line("  tactotum add \"Open Lumen and turn off all lights\" --when \"every day at 23:00\"");
        } else {
            show::table(&cards.iter().map(row).collect::<Vec<_>>());
        }
        Ok(())
    }

    pub async fn show(&mut self, task: &str) -> Done {
        let card = self.task(task).await?;
        if self.json {
            show::json(&card);
        } else {
            show::task(&card);
        }
        Ok(())
    }

    pub async fn edit(&mut self, task: &str) -> Done {
        let id = self.task(task).await?.task.id;
        let Reply::Settings(card) = self.client.ask(Request::Settings).await? else { return Err(strange()) };
        edit(&Path::new(&card.tasks_folder).join(format!("{}.md", id.0)))?;
        // The service notices by itself, but perhaps not as quickly as we ask.
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        let cards = self.tasks().await?;
        let card = cards.into_iter().find(|card| card.task.id == id);
        let card = card.ok_or_else(|| Trouble::new("The file is gone, and so is the task.", None))?;
        if let Some(problem) = card.problem {
            return Err(Trouble::new(format!("The task is not in force: {problem}"), "Edit it once more."));
        }
        show::reading(&card.reading);
        Ok(())
    }

    pub async fn delete(&mut self, task: &str, yes: bool) -> Done {
        let task = self.task(task).await?.task;
        if !yes && !confirm(&format!("Delete “{}”?", task.title)) {
            return Err(Trouble::new("Nothing was deleted.", "Add --yes if nobody is there to be asked."));
        }
        let said = format!("“{}” is deleted.", task.title);
        self.just_do(Request::DeleteTask { task: task.id }, said).await
    }

    pub async fn switch(&mut self, task: &str, on: bool) -> Done {
        let task = self.task(task).await?.task;
        self.save(Task { enabled: on, ..task }).await
    }

    /// A schedule as it should be saved: as it was written, or, if it took a model to understand it, in words that
    /// need no model.
    pub async fn in_our_words(&mut self, when: String) -> Result<String, Trouble> {
        if when.trim().is_empty() {
            return Ok(when);
        }
        let (reading, by_model) = self.understand(&when).await?;
        if !by_model {
            return Ok(when);
        }
        if !self.json {
            show::line(format!("A model has read “{}” like this:", plain(&when, 80)));
        }
        Ok(reading.plain)
    }

    /// What a schedule means, and whether it took a model to understand it.
    async fn understand(&mut self, when: &str) -> Result<(Reading, bool), Trouble> {
        let read = Request::ReadSchedule { when: when.to_owned() };
        let Reply::Reading(reading) = self.client.ask(read).await? else { return Err(strange()) };
        if reading.problem.is_none() {
            return Ok((reading, false));
        }
        // If no model can help either, the first answer says best what is wrong.
        match self.client.ask(Request::InterpretSchedule { when: when.to_owned() }).await {
            Ok(Reply::Reading(interpreted)) => Ok((interpreted, true)),
            _ => Ok((reading, false)),
        }
    }

    pub async fn when(&mut self, when: String) -> Done {
        let (reading, _) = self.understand(&when).await?;
        if self.json {
            show::json(&reading);
        } else {
            show::reading(&reading);
        }
        if reading.problem.is_some() { Err(Trouble::NotDone) } else { Ok(()) }
    }

    pub async fn forget(&mut self, task: &str) -> Done {
        let task = self.task(task).await?.task;
        let said = format!("The next run of “{}” works out anew how it is done.", task.title);
        self.just_do(Request::ForgetRoute { task: task.id }, said).await
    }
}

fn row(card: &TaskCard) -> Vec<String> {
    let task = &card.task;
    let state = if card.problem.is_some() || card.reading.problem.is_some() {
        "has a mistake".to_owned()
    } else if !task.enabled {
        "off".to_owned()
    } else if let Some(next) = card.reading.next.first() {
        format!("next {}", show::when(*next))
    } else {
        "when you start it".to_owned()
    };
    vec![task.id.0.clone(), plain(&task.title, 50), card.reading.plain.clone(), state]
}
