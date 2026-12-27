//! Notebooks and journals.

use std::collections::BTreeSet;

use tactotum_core::memory::{JournalEntry, Notebook};
use tactotum_core::run::RunId;
use tactotum_core::task::{Memory, Task, TaskId};
use tactotum_pilot::Remembered;
use tactotum_protocol::{Failure, News, NotebookCard, NotebookVersion};
use tactotum_store::{NewEntry, NotebookState};

use super::Desk;
use crate::store::{failure, told};

/// So many entries of the journal are given to the model without being asked for.
const LAST_ENTRIES: u32 = 5;

/// The name of the notebook that a task uses, if it uses one. Something that is done just once has nowhere to
/// keep one of its own.
pub fn notebook_of(task: &Task) -> Option<String> {
    match &task.memory {
        Memory::Off => None,
        Memory::Own => Some(task.id.0.clone()).filter(|name| !name.is_empty()),
        Memory::Shared(name) => Some(name.clone()),
    }
}

impl Desk {
    /// What a task remembers.
    pub fn remembered(&self, task: &Task) -> Result<Option<Remembered>, Failure> {
        let Some(name) = notebook_of(task) else { return Ok(None) };
        let (notebook, _) = self.store.notebooks.read(&name).map_err(told)?;
        let journal = self.store.database.last_entries(&name, LAST_ENTRIES).map_err(told)?;
        Ok(Some(Remembered { notebook, journal }))
    }

    /// Writes a page, and remembers what stood there before, also if a person has changed it with an editor.
    pub fn write_notebook(&self, notebook: &Notebook, run: Option<&RunId>) -> Result<(), Failure> {
        let (before, changed) = self.store.notebooks.read(&notebook.name).map_err(told)?;
        let now = self.now();
        if !before.text.is_empty() {
            let state = NotebookState { at: changed.unwrap_or(now), run: None, text: before.text };
            self.store.database.add_version(&notebook.name, &state).map_err(told)?;
        }
        self.store.notebooks.write(notebook).map_err(told)?;
        let state = NotebookState { at: now, run: run.cloned(), text: notebook.text.clone() };
        self.store.database.add_version(&notebook.name, &state).map_err(told)?;
        self.tell(News::Notebooks);
        Ok(())
    }

    /// Adds to the journal, searchable by meaning if there is a model for that.
    pub async fn write_journal(&self, notebook: &str, entry: JournalEntry) -> Result<(), Failure> {
        let vector = self.meaning(&entry.text).await;
        let new = NewEntry { notebook: notebook.to_owned(), entry, vector };
        self.store.database.add_entry(&new).map_err(told)?;
        self.tell(News::Notebooks);
        Ok(())
    }

    /// The best matches first, or the newest first if nothing is searched for.
    pub async fn journal(&self, name: &str, search: &str, limit: u32) -> Result<Vec<JournalEntry>, Failure> {
        if search.trim().is_empty() {
            return self.store.database.last_entries(name, limit).map_err(told);
        }
        let meaning = self.meaning(search).await;
        let meaning = meaning.as_ref().map(|(model, vector)| (model.as_str(), vector.as_slice()));
        self.store.database.search_journal(name, search, meaning, limit).map_err(told)
    }

    /// The vector of a text and the model that has made it. Without one, the search by words has to do.
    async fn meaning(&self, text: &str) -> Option<(String, Vec<f32>)> {
        let model = self.search_model().await?;
        match model.embed(&[text.to_owned()]).await? {
            Ok(vectors) => Some((model.name(), vectors.into_iter().next()?)),
            Err(error) => {
                tracing::warn!(%error, "the journal is only searched by words");
                None
            }
        }
    }

    pub fn notebooks(&self) -> Result<Vec<NotebookCard>, Failure> {
        let tasks: Vec<(TaskId, String)> = {
            let state = self.state();
            let tasks = state.tasks.values().map(|known| &known.file.task);
            tasks.filter_map(|task| Some((task.id.clone(), notebook_of(task)?))).collect()
        };
        // Also those that nothing is written in yet, and those that nobody uses any more.
        let names = self.store.notebooks.names().map_err(told)?;
        let names: BTreeSet<String> =
            names.into_iter().chain(tasks.iter().map(|(_, name)| name.clone())).collect();
        let card = |name: String| {
            let (notebook, changed) = self.store.notebooks.read(&name).map_err(told)?;
            let (entries, _) = self.store.database.count_entries(&name).map_err(told)?;
            let users = tasks.iter().filter(|(_, other)| *other == name).map(|(task, _)| task.clone());
            Ok(NotebookCard { notebook, changed, tasks: users.collect(), entries })
        };
        names.into_iter().map(card).collect()
    }

    pub fn versions(&self, name: &str) -> Result<Vec<NotebookVersion>, Failure> {
        let (now, _) = self.store.notebooks.read(name).map_err(told)?;
        let versions = self.store.database.versions(name).map_err(told)?;
        // What it says now is not an earlier version.
        let earlier = versions.into_iter().skip_while(|version| version.text == now.text);
        Ok(earlier.map(|state| NotebookVersion { at: state.at, run: state.run, text: state.text }).collect())
    }

    /// Whether a run goes on that will write in this notebook at its end.
    fn is_being_written(&self, name: &str) -> bool {
        let state = self.state();
        let mut tasks =
            state.running.values().filter_map(|running| state.tasks.get(running.run.task.as_ref()?));
        tasks.any(|known| notebook_of(&known.file.task).as_deref() == Some(name))
    }

    pub fn delete_notebook(&self, name: &str) -> Result<(), Failure> {
        if self.is_being_written(name) {
            return Err(failure("a task is writing in this notebook", "Stop it, or wait until it is done."));
        }
        self.store.notebooks.delete(name).map_err(told)?;
        self.store.database.delete_notebook(name).map_err(told)?;
        self.tell(News::Notebooks);
        Ok(())
    }
}
