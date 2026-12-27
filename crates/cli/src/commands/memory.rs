//! Notebooks and journals.

use tactotum_core::memory::Notebook;
use tactotum_core::text::plain;
use tactotum_protocol::{NotebookCard, NotebookVersion, Reply, Request};

use super::{Desk, Done, confirm, edit, strange};
use crate::client::Trouble;
use crate::show;

/// What to do with a notebook.
pub struct Wish {
    pub edit: bool,
    pub versions: bool,
    pub restore: Option<usize>,
    pub delete: bool,
}

impl Desk {
    pub async fn notebook(&mut self, name: Option<String>, wish: Wish) -> Done {
        let Reply::Notebooks(cards) = self.client.ask(Request::Notebooks).await? else {
            return Err(strange());
        };
        let Some(name) = name else {
            if self.json {
                show::json(&cards);
            } else if cards.is_empty() {
                show::line(
                    "There are no notebooks. A task gets one with “tactotum change TASK --memory own”.",
                );
            } else {
                show::table(&cards.iter().map(row).collect::<Vec<_>>());
            }
            return Ok(());
        };
        let card = cards.into_iter().find(|card| card.notebook.name == name);
        let card = card.ok_or_else(|| {
            Trouble::new(
                format!("There is no notebook called “{}”.", plain(&name, 60)),
                "“tactotum notebook” lists them.",
            )
        })?;
        if wish.delete {
            if !confirm(&format!("Delete the notebook “{name}” and its journal? This cannot be undone."))
            {
                return Err(Trouble::new("Nothing was deleted.", None));
            }
            return self.just_do(Request::DeleteNotebook { name }, "Deleted.").await;
        }
        if wish.edit {
            return self.edit_notebook(card.notebook).await;
        }
        if wish.versions || wish.restore.is_some() {
            return self.versions(name, wish.restore).await;
        }
        if self.json {
            show::json(&card);
        } else if card.notebook.text.trim().is_empty() {
            show::line("Nothing has been written yet.");
        } else {
            show::line(card.notebook.text.trim_end());
        }
        Ok(())
    }

    async fn edit_notebook(&mut self, notebook: Notebook) -> Done {
        let file = tempfile::Builder::new().prefix("tactotum-").suffix(".md").tempfile()?;
        std::fs::write(file.path(), &notebook.text)?;
        edit(file.path())?;
        let text = std::fs::read_to_string(file.path())?;
        if text == notebook.text {
            show::aside("Nothing was changed.");
            return Ok(());
        }
        self.just_do(Request::WriteNotebook(Notebook { text, ..notebook }), "Saved. The next run reads it.")
            .await
    }

    async fn versions(&mut self, name: String, restore: Option<usize>) -> Done {
        let Reply::Versions(versions) = self.client.ask(Request::Versions { name: name.clone() }).await?
        else {
            return Err(strange());
        };
        if let Some(number) = restore {
            let version = number.checked_sub(1).and_then(|index| versions.into_iter().nth(index));
            let version =
                version.ok_or_else(|| Trouble::new("There is no version with this number.", None))?;
            let notebook = Notebook { name, text: version.text };
            return self.just_do(Request::WriteNotebook(notebook), "This version is in force again.").await;
        }
        if self.json {
            show::json(&versions);
        } else if versions.is_empty() {
            show::line("There are no earlier versions.");
        }
        for (number, NotebookVersion { at, run, text }) in (1..).zip(&versions).filter(|_| !self.json) {
            let by = run.as_ref().map_or_else(|| "by hand".to_owned(), |run| format!("by the run {}", run.0));
            show::line(format!("--- {number}: written {} {by}", show::when(*at)));
            show::line(text.trim_end());
        }
        Ok(())
    }

    pub async fn journal(&mut self, name: String, search: Option<String>, limit: u32) -> Done {
        let request = Request::Journal { name, search: search.unwrap_or_default(), limit };
        let Reply::Journal(entries) = self.client.ask(request).await? else { return Err(strange()) };
        if self.json {
            show::json(&entries);
        } else if entries.is_empty() {
            show::line("Nothing was found.");
        }
        for entry in entries.iter().filter(|_| !self.json) {
            show::line(format!("{} ({})", show::when(entry.at), entry.run.0));
            show::line(format!("  {}", plain(&entry.text, 1000)));
        }
        Ok(())
    }
}

fn row(card: &NotebookCard) -> Vec<String> {
    let users: Vec<&str> = card.tasks.iter().map(|task| task.0.as_str()).collect();
    let users = if users.is_empty() {
        "not used any more".to_owned()
    } else {
        format!("used by {}", users.join(", "))
    };
    let changed = card.changed.map(|at| format!("written {}", show::when(at))).unwrap_or_default();
    vec![card.notebook.name.clone(), users, format!("{} entries in its journal", card.entries), changed]
}
