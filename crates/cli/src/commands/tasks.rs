//! Tasks and when they are due.

use std::io::Read as _;
use std::path::Path;

use tactotum_core::task::{Allowed, Memory, Task, TaskId, WhenInUse};
use tactotum_core::text::plain;
use tactotum_protocol::{Reading, Reply, Request, Skip, TaskCard, just_once};

use super::{Desk, Done, confirm, edit, strange};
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
        self.apply(&mut task, what).await?;
        self.save(task).await
    }

    pub async fn change(&mut self, task: &str, instructions: Option<String>, what: What) -> Done {
        let mut task = self.task(task).await?.task;
        if let Some(instructions) = instructions {
            task.instructions = instructions;
        }
        self.apply(&mut task, what).await?;
        self.save(task).await
    }

    async fn save(&mut self, task: Task) -> Done {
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
        } else if cards.is_empty() {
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

    pub async fn next(&mut self, days: u32) -> Done {
        let Reply::Upcoming(due) = self.client.ask(Request::Upcoming { days }).await? else {
            return Err(strange());
        };
        if self.json {
            show::json(&due);
        } else if due.is_empty() {
            show::line(format!("Nothing is due within {days} days."));
        } else {
            show::table(&due.iter().map(show::due_row).collect::<Vec<_>>());
        }
        Ok(())
    }

    pub async fn skip(&mut self, task: &str, times: u32, today: bool) -> Done {
        let task = self.task(task).await?.task;
        let how = if today { Skip::Today } else { Skip::Next(times) };
        self.client.ask(Request::Skip { task: task.id.clone(), how }).await?;
        self.say_next(&task.id, &task.title).await
    }

    pub async fn later(&mut self, task: &str, minutes: Option<u32>) -> Done {
        let task = self.task(task).await?.task;
        self.client.ask(Request::Later { task: task.id.clone(), minutes }).await?;
        self.say_next(&task.id, &task.title).await
    }

    pub async fn unskip(&mut self, task: &str) -> Done {
        let task = self.task(task).await?.task;
        self.client.ask(Request::Unskip { task: task.id.clone(), at: None }).await?;
        self.say_next(&task.id, &task.title).await
    }

    /// When a task really runs next.
    async fn say_next(&mut self, task: &TaskId, title: &str) -> Done {
        let Reply::Upcoming(due) = self.client.ask(Request::Upcoming { days: 366 }).await? else {
            return Err(strange());
        };
        let next = due.into_iter().find(|due| due.task == *task && !due.skipped);
        if self.json {
            show::json(&next);
        } else if let Some(next) = next {
            show::line(format!("“{title}” runs next {}.", show::when(next.at)));
        } else {
            show::line(format!("“{title}” does not run any more within a year."));
        }
        Ok(())
    }

    pub async fn pause(&mut self, paused: bool) -> Done {
        let said = if paused {
            "Nothing starts by itself any more. “tactotum resume” ends this."
        } else {
            "Tasks start by themselves again. What was due meanwhile is not made up for."
        };
        self.just_do(Request::Pause { paused, until: None }, said).await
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
    vec![task.id.0.clone(), plain(&task.title, 40), card.reading.plain.clone(), state]
}
