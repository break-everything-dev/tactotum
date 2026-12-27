//! What each command does.

mod learn;
mod life;
mod memory;
mod phones;
mod runs;
mod settings;
mod tasks;
mod times;

use std::path::Path;
use std::process::Command as Program;

use tactotum_core::phone::{Phone, PhoneId, Reach};
use tactotum_core::text::plain;
use tactotum_protocol::{Failure, Reply, Request, Secret, TaskCard};

use crate::arguments::{Command, Service};
use crate::client::{Client, Trouble};
use crate::show;

pub type Done = Result<(), Trouble>;

/// A connection, and how answers are to be printed.
pub struct Desk {
    pub client: Client,
    pub json: bool,
}

/// Does what was typed.
pub async fn run(command: Command, json: bool) -> Done {
    // These do without a service, or have their own way with it.
    match command {
        Command::Service { command: Some(command), .. } if !matches!(command, Service::Run) => {
            return life::service(command, json).await;
        }
        Command::Doctor => return life::doctor(json).await,
        Command::Uninstall { yes } => return life::uninstall(yes).await,
        Command::Mcp { may_send, may_delete } => return crate::mcp::serve(may_send, may_delete).await,
        _ => {}
    }
    let mut desk = Desk { client: Client::call_or_start().await?, json };
    match command {
        Command::Do { instructions, how, now, no_wait } => {
            desk.do_once(instructions, how, now, no_wait).await
        }
        Command::Add { instructions, what } => desk.add(instructions, what).await,
        Command::Change { task, instructions, what } => desk.change(&task, instructions, what).await,
        Command::List => desk.list().await,
        Command::Show { task } => desk.show(&task).await,
        Command::Edit { task } => desk.edit(&task).await,
        Command::Delete { task, yes } => desk.delete(&task, yes).await,
        Command::On { task } => desk.switch(&task, true).await,
        Command::Off { task } => desk.switch(&task, false).await,
        Command::When { when } => desk.when(when).await,
        Command::Run { task, no_wait } => desk.run_now(&task, no_wait).await,
        Command::Stop { run } => desk.stop(run).await,
        Command::Answer { answer, run } => desk.answer(answer, run).await,
        Command::Next { days } => desk.next(days).await,
        Command::Skip { task, which, today } => {
            desk.skip(&task, if today { "today".to_owned() } else { which.join(" ") }).await
        }
        Command::Later { task, minutes } => desk.later(&task, minutes).await,
        Command::Unskip { task, which } => desk.unskip(&task, &which.join(" ")).await,
        Command::Pause { until } => desk.pause(&until.join(" ")).await,
        Command::Resume => desk.resume().await,
        Command::Log { what, limit } => desk.log(what, limit).await,
        Command::Seen { run } => desk.seen(run).await,
        Command::Film { what, path } => desk.film(what, path).await,
        Command::Keep { run, no } => desk.keep(&run, !no).await,
        Command::Discard { run } => desk.discard(&run).await,
        Command::Forget { task } => desk.forget(&task).await,
        Command::Phones => desk.phones().await,
        Command::Nearby => desk.nearby().await,
        Command::Pair { address } => desk.pair(address).await,
        Command::Connect { address } => desk.connect(address).await,
        Command::Disconnect { phone } => desk.disconnect(phone).await,
        Command::UnlockCode(command) => desk.unlock_code(command).await,
        Command::Apps { phone } => desk.apps(phone).await,
        Command::Learn { phone } => desk.learn(phone).await,
        Command::Notebook { name, edit, versions, restore, delete } => {
            desk.notebook(name, memory::Wish { edit, versions, restore, delete }).await
        }
        Command::Journal { name, search, limit } => desk.journal(name, search, limit).await,
        Command::Models { command } => desk.models(command).await,
        Command::Key(command) => desk.key(command).await,
        Command::Settings { key, value, edit } => desk.settings(key, value, edit).await,
        Command::Service { .. }
        | Command::Doctor
        | Command::Uninstall { .. }
        | Command::Mcp { .. }
        | Command::Completions { .. }
        | Command::Manual { .. } => Ok(()),
    }
}

/// The service has answered with something else than it should.
pub fn strange() -> Trouble {
    Trouble::new("The service gave a strange answer.", "Restart it: “tactotum service restart”.")
}

impl Desk {
    /// Asks for something that has no answer, and says that it is done.
    pub async fn just_do(&mut self, request: Request, said: impl AsRef<str>) -> Done {
        self.client.ask(request).await?;
        if !self.json {
            show::line(said);
        }
        Ok(())
    }

    pub async fn tasks(&mut self) -> Result<Vec<TaskCard>, Trouble> {
        match self.client.ask(Request::Tasks).await? {
            Reply::Tasks(tasks) => Ok(tasks),
            _ => Err(strange()),
        }
    }

    /// The task that is meant: by its name, its title, or the beginning of either.
    pub async fn task(&mut self, wanted: &str) -> Result<TaskCard, Trouble> {
        find_task(&self.tasks().await?, wanted)
    }

    /// The phone that is meant, or the only one.
    pub async fn phone(&mut self, wanted: Option<&str>) -> Result<PhoneId, Trouble> {
        let Reply::Phones(cards) = self.client.ask(Request::Phones).await? else { return Err(strange()) };
        find_phone(cards.into_iter().map(|card| card.phone).collect(), wanted)
    }
}

pub fn find_task(tasks: &[TaskCard], wanted: &str) -> Result<TaskCard, Trouble> {
    let name = as_name(wanted);
    let matches = |fits: &dyn Fn(&str) -> bool| -> Vec<&TaskCard> {
        tasks
            .iter()
            .filter(|card| fits(&as_name(&card.task.id.0)) || fits(&as_name(&card.task.title)))
            .collect()
    };
    let exact = matches(&|other| other == name);
    let found =
        if exact.is_empty() && !name.is_empty() { matches(&|other| other.starts_with(&name)) } else { exact };
    match found.as_slice() {
        [only] => Ok((*only).clone()),
        [] => Err(Trouble::new(
            format!("There is no task called “{}”.", plain(wanted, 60)),
            "“tactotum list” shows all of them.",
        )),
        several => {
            let names: Vec<&str> = several.iter().map(|card| card.task.id.0.as_str()).collect();
            Err(Trouble::new(
                format!("This could be any of these: {}.", names.join(", ")),
                "Type a little more.",
            ))
        }
    }
}

/// "Lamps off!" and `lamps-off` are the same. A task that was given another title is found by that as well.
fn as_name(text: &str) -> String {
    let letters = text.chars().flat_map(char::to_lowercase);
    let letters: String = letters.map(|letter| if letter.is_alphanumeric() { letter } else { ' ' }).collect();
    letters.split_whitespace().collect::<Vec<_>>().join("-")
}

pub fn find_phone(phones: Vec<Phone>, wanted: Option<&str>) -> Result<PhoneId, Trouble> {
    if let Some(wanted) = wanted {
        let lower = wanted.to_lowercase();
        let known =
            phones.into_iter().find(|phone| phone.id.0 == wanted || phone.name.to_lowercase() == lower);
        // One that is not here now may be meant for later.
        return Ok(known.map_or_else(|| PhoneId(wanted.to_owned()), |phone| phone.id));
    }
    let ready: Vec<&Phone> = phones.iter().filter(|phone| phone.reach == Reach::Ready).collect();
    match (ready.as_slice(), phones.as_slice()) {
        ([only], _) => Ok(only.id.clone()),
        // It cannot be used yet, but it is the one that is meant.
        ([], [only]) => Ok(only.id.clone()),
        ([], _) => Err(Trouble::new("No phone is connected.", "“tactotum doctor” says what is missing.")),
        _ => Err(Trouble::new("There are several phones.", "Say which one. “tactotum phones” lists them.")),
    }
}

/// Asks a question that is answered with yes or no. Without somebody to ask, the answer is no.
pub fn confirm(question: &str) -> bool {
    if !show::somebody_is_there() {
        return false;
    }
    ask(&format!("{question} [y/N] "))
        .is_some_and(|answer| ["y", "yes"].contains(&answer.to_lowercase().as_str()))
}

/// The same for something that is most likely wanted: whoever just presses Enter agrees.
pub fn agree(question: &str) -> bool {
    ask(&format!("{question} [Y/n] "))
        .is_some_and(|answer| ["", "y", "yes"].contains(&answer.to_lowercase().as_str()))
}

/// Asks for a line.
pub fn ask(question: &str) -> Option<String> {
    use std::io::Write as _;
    let mut stderr = std::io::stderr();
    write!(stderr, "{question}").and_then(|()| stderr.flush()).ok()?;
    let mut line = String::new();
    std::io::stdin().read_line(&mut line).ok().filter(|&count| count > 0)?;
    Some(line.trim().to_owned())
}

/// Asks for a secret. It cannot be seen while it is typed. If nobody sits there, it is the first line of the
/// standard input.
pub fn ask_secret(question: &str) -> Result<Secret, Trouble> {
    use std::io::IsTerminal as _;
    let mut typed = if std::io::stdin().is_terminal() {
        rpassword::prompt_password(question)?
    } else {
        let mut line = String::new();
        std::io::stdin().read_line(&mut line)?;
        line
    };
    typed.truncate(typed.trim_end_matches(['\r', '\n']).len());
    if typed.is_empty() { Err(Trouble::new("Nothing was typed.", None)) } else { Ok(Secret(typed)) }
}

/// Opens a file in the editor of the user and waits until it is closed.
pub fn edit(file: &Path) -> Done {
    let editor = ["VISUAL", "EDITOR"]
        .iter()
        .find_map(|name| std::env::var(name).ok())
        .filter(|editor| !editor.trim().is_empty());
    let editor = editor.unwrap_or_else(|| "nano".to_owned());
    // It may have options: `code --wait`.
    let mut words = editor.split_whitespace();
    let program = words.next().unwrap_or("nano");
    let status = Program::new(program).args(words).arg(file).status();
    match status {
        Ok(status) if status.success() => Ok(()),
        Ok(_) => Err(Trouble::new("The editor has given up.", None)),
        Err(why) => Err(Trouble::Failed(Failure {
            what: format!("The editor {program} cannot be started: {why}."),
            hint: Some(format!("Set the variable EDITOR, or open {} yourself.", file.display())),
        })),
    }
}
