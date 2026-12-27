//! The folder with the tasks: one Markdown file for each, that people may write themselves.
//!
//! ```text
//! ---
//! when: every day at 19:30
//! memory: own
//! ---
//! Open Lumen and turn on the lamps in the living room.
//! ```

mod document;
mod fields;

use std::fs;
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use tactotum_core::task::{Task, TaskId, title_from};

use crate::{StoreError, files};
use document::Document;

const ENDING: &str = ".md";

/// A task as its file says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskFile {
    /// The task. If something is wrong with the file, what could be read of it, and not in force.
    pub task: Task,
    /// When the file was last changed.
    pub changed: Option<Timestamp>,
    /// What is wrong with it, in words for people.
    pub problem: Option<String>,
}

/// The folder with the tasks.
#[derive(Debug, Clone)]
pub struct TaskFolder {
    path: PathBuf,
}

impl TaskFolder {
    /// The tasks in this folder.
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// The folder.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Where a task is, or would be.
    pub fn file(&self, id: &TaskId) -> Result<PathBuf, StoreError> {
        if files::is_name(&id.0) {
            Ok(self.path.join(format!("{}{ENDING}", id.0)))
        } else {
            Err(StoreError::BadName(tactotum_core::text::plain(&id.0, 60)))
        }
    }

    /// All tasks, by name. One that cannot be read has a [`TaskFile::problem`].
    pub fn list(&self) -> Result<Vec<TaskFile>, StoreError> {
        let names = files::names(&self.path, ENDING)?;
        names.into_iter().filter_map(|name| self.read(&TaskId(name)).transpose()).collect()
    }

    /// One task, or `None` if there is no such file.
    pub fn read(&self, id: &TaskId) -> Result<Option<TaskFile>, StoreError> {
        let file = self.file(id)?;
        let text = match files::read(&file) {
            Ok(Some(text)) => text,
            Ok(None) => return Ok(None),
            Err(StoreError::File { why, .. }) => {
                let task = Task { enabled: false, ..fields::blank(id) };
                let problem = Some(format!("The file cannot be read: {why}."));
                return Ok(Some(TaskFile { task, changed: None, problem }));
            }
            Err(error) => return Err(error),
        };
        let (mut task, problem) = fields::read(id, &Document::parse(&text));
        task.enabled &= problem.is_none();
        let changed = fs::metadata(&file).and_then(|about| about.modified()).ok();
        let changed = changed.and_then(|time| Timestamp::try_from(time).ok());
        Ok(Some(TaskFile { task, changed, problem }))
    }

    /// Keeps a task and says what it is called now. An empty id gets one from the title, and an empty title one from the
    /// first words of the instructions.
    ///
    /// Only what has changed is written; comments, order and anything we do not know stay as they are. A file with a
    /// mistake in it is not touched.
    pub fn save(&self, task: &Task) -> Result<TaskId, StoreError> {
        files::private_folder(&self.path)?;
        let mut task = task.clone();
        if task.id.0.is_empty() {
            // The name of a file is typed now and then, so it is shorter than a title.
            let first_words = task.instructions.split_whitespace().take(6).collect::<Vec<_>>().join(" ");
            let name = if task.title.trim().is_empty() {
                task.title = title_from(&task.instructions);
                &first_words
            } else {
                &task.title
            };
            let taken = files::names(&self.path, ENDING)?;
            let is_taken = |name: &str| taken.iter().any(|other| other.eq_ignore_ascii_case(name));
            task.id = TaskId(files::name_from(name, is_taken));
        }
        let id = task.id.clone();
        let file = self.file(&id)?;
        let old = files::read(&file)?;
        let mut document = Document::parse(old.as_deref().unwrap_or_default());
        let (before, problem) = fields::read(&id, &document);
        if let (Some(_), Some(what)) = (&old, problem) {
            return Err(StoreError::Mistake { file: format!("{}{ENDING}", id.0), what });
        }
        fields::write(&mut document, &before, &task);
        let text = document.to_string();
        if old.as_ref() != Some(&text) {
            files::write(&file, text.as_bytes())?;
        }
        Ok(id)
    }

    /// Deletes a task.
    pub fn delete(&self, id: &TaskId) -> Result<(), StoreError> {
        files::remove(&self.file(id)?)
    }
}

#[cfg(test)]
mod tests {
    use tactotum_core::phone::PhoneId;
    use tactotum_core::task::{Allowed, Memory, WhenInUse};

    use super::*;

    fn folder() -> (tempfile::TempDir, TaskFolder) {
        let home = tempfile::tempdir().unwrap();
        let folder = TaskFolder::new(home.path().join("tasks"));
        fs::create_dir(folder.path()).unwrap();
        (home, folder)
    }

    fn id(name: &str) -> TaskId {
        TaskId(name.into())
    }

    fn lights() -> Task {
        Task {
            title: "Evening lights".into(),
            instructions: "Open Lumen.\n\nTurn on the lamps in the living room.".into(),
            when: "every day at 19:30".into(),
            ..fields::blank(&TaskId::default())
        }
    }

    #[test]
    fn a_new_task_is_a_short_file() {
        let (_home, folder) = folder();
        let id = folder.save(&lights()).unwrap();
        let text = fs::read_to_string(folder.file(&id).unwrap()).unwrap();
        assert_eq!(id.0, "evening-lights");
        assert_eq!(
            text,
            "---\nwhen: every day at 19:30\n---\nOpen Lumen.\n\nTurn on the lamps in the living room.\n"
        );
    }

    #[test]
    fn everything_survives_the_journey() {
        let (_home, folder) = folder();
        let task = Task {
            title: "“Diary”: a # and a \\ and \"quotes\"".into(),
            instructions: "---\nA line of dashes is no trouble.\n---".into(),
            enabled: false,
            phone: Some(PhoneId("10.0.0.7:5555".into())),
            memory: Memory::Shared("plan: b".into()),
            allowed: Allowed {
                send: true,
                delete: true,
                apps: vec!["com.example.a".into(), "com.example.b".into()],
            },
            in_use: WhenInUse::Skip,
            minutes: 25,
            film: false,
            models: Some("small ones".into()),
            ..lights()
        };
        let id = folder.save(&task).unwrap();
        let read = folder.read(&id).unwrap().unwrap();
        assert_eq!(read.problem, None);
        assert_eq!(read.task, Task { id, ..task });
    }

    #[test]
    fn what_a_person_has_written_stays_as_it_is() {
        let (_home, folder) = folder();
        let text = "---\n# My favourite.\nmood: cosy   # nobody knows this\nminutes: 20  # it is slow\n\nwhen: \
                    \"daily at 9\"\n---\n\n\n  Open Lumen.\n\n\n";
        let file = folder.file(&id("lights")).unwrap();
        fs::write(&file, text).unwrap();
        let task = folder.read(&id("lights")).unwrap().unwrap().task;
        folder.save(&task).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), text, "nothing has changed");

        folder.save(&Task { minutes: 30, memory: Memory::Own, ..task }).unwrap();
        let expected = text.replace("minutes: 20", "minutes: 30").replace("9\"\n", "9\"\nmemory: own\n");
        assert_eq!(fs::read_to_string(&file).unwrap(), expected);
    }

    #[test]
    fn what_is_as_usual_again_is_left_out() {
        let (_home, folder) = folder();
        let file = folder.file(&id("lights")).unwrap();
        fs::write(&file, "---\nwhen: daily at 9\nfilm: no\n---\nOpen Lumen.\n").unwrap();
        let task = folder.read(&id("lights")).unwrap().unwrap().task;
        folder.save(&Task { film: true, when: String::new(), ..task }).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "Open Lumen.\n");
    }

    #[test]
    fn a_file_with_a_mistake_is_shown_not_in_force_and_never_overwritten() {
        let (_home, folder) = folder();
        for (text, word) in [
            ("---\nminutes: soon\n---\nx", "soon"),
            ("---\nmay: pay\n---\nx", "pay"),
            ("---\nwhen: daily at 9\nx", "---"),
            ("---\nwhen: daily\nwhen: weekly\n---\nx", "when"),
            ("---\nfilm: maybe\n---\nx", "maybe"),
            ("---\njust words\n---\nx", "just words"),
            ("---\nwhen: daily\n---\n", "instructions"),
        ] {
            let file = folder.file(&id("x")).unwrap();
            fs::write(&file, text).unwrap();
            let read = folder.read(&id("x")).unwrap().unwrap();
            assert!(read.problem.as_ref().is_some_and(|problem| problem.contains(word)), "{text}: {read:?}");
            assert!(!read.task.enabled, "{text}");
            assert!(matches!(folder.save(&read.task), Err(StoreError::Mistake { .. })), "{text}");
            assert_eq!(fs::read_to_string(&file).unwrap(), text);
        }
    }

    #[test]
    fn a_file_that_is_no_text_does_not_hide_the_others() {
        let (_home, folder) = folder();
        folder.save(&lights()).unwrap();
        fs::write(folder.path().join("noise.md"), [0xff, 0xfe, 0x00]).unwrap();
        fs::create_dir(folder.path().join("folder.md")).unwrap();
        fs::write(folder.path().join("notes.txt"), "not a task").unwrap();
        let tasks = folder.list().unwrap();
        let problems: Vec<bool> = tasks.iter().map(|task| task.problem.is_some()).collect();
        assert_eq!(problems, [false, true, true], "{tasks:?}");
    }

    #[test]
    fn a_name_from_outside_cannot_leave_the_folder() {
        let (_home, folder) = folder();
        for bad in ["../settings", "/tmp/x", ".x"] {
            assert!(matches!(folder.read(&id(bad)), Err(StoreError::BadName(_))));
            assert!(folder.delete(&id(bad)).is_err());
            assert!(folder.save(&Task { id: id(bad), ..lights() }).is_err());
        }
    }

    #[test]
    fn two_tasks_with_the_same_title_are_two_files() {
        let (_home, folder) = folder();
        let names = [folder.save(&lights()).unwrap().0, folder.save(&lights()).unwrap().0];
        assert_eq!(names, ["evening-lights", "evening-lights-2"]);
        assert_eq!(folder.list().unwrap()[1].task.title, "Evening lights");
    }
}
