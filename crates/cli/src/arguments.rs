//! What can be typed.

use clap::{Args, Parser, Subcommand, ValueEnum};

/// Does things on your Android phone while you are away. You say what and when in plain English.
///
/// Begin with `tactotum doctor`, which looks whether everything is there. Then, for example:
///
///   tactotum do "Open Lumen and turn off all lights"
///
///   tactotum add "Open Lumen and turn off all lights" --when "every day at 23:00"
#[derive(Debug, Parser)]
#[command(name = "tactotum", version, arg_required_else_help = true, disable_help_subcommand = true)]
pub struct Arguments {
    /// Print answers as JSON, for other programs.
    #[arg(long, global = true)]
    pub json: bool,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Do something now, just once.
    Do {
        /// What to do, in plain English.
        instructions: String,
        #[command(flatten)]
        how: How,
        /// Do it now, even if a time stands in the sentence.
        #[arg(long)]
        now: bool,
        /// Do not wait until it is done.
        #[arg(long)]
        no_wait: bool,
    },
    /// Add a task.
    Add {
        /// What to do, in plain English, and when: "Turn off the lamps every day at 23:00". `-` reads it from the
        /// standard input.
        instructions: String,
        #[command(flatten)]
        what: What,
    },
    /// Change something about a task. What is not mentioned stays as it is.
    Change {
        /// The task: its name in `tactotum list`, or the beginning of it.
        task: String,
        /// New instructions, in plain English.
        #[arg(long)]
        instructions: Option<String>,
        #[command(flatten)]
        what: What,
    },
    /// All tasks.
    List,
    /// Everything about a task.
    Show {
        /// The task: its name in `tactotum list`, or the beginning of it.
        task: String,
    },
    /// Open the file of a task in your editor (the variable VISUAL or EDITOR).
    Edit {
        /// The task: its name in `tactotum list`, or the beginning of it.
        task: String,
    },
    /// Delete a task, with its notebook if nobody shares that.
    Delete {
        /// The task: its name in `tactotum list`, or the beginning of it.
        task: String,
        /// Do not ask.
        #[arg(long)]
        yes: bool,
    },
    /// Switch the schedule of a task on.
    On {
        /// The task: its name in `tactotum list`, or the beginning of it.
        task: String,
    },
    /// Switch the schedule of a task off.
    Off {
        /// The task: its name in `tactotum list`, or the beginning of it.
        task: String,
    },
    /// What a schedule in plain English means. Changes nothing.
    When {
        /// Such as "every other Tuesday at noon".
        when: String,
    },

    /// Run a task now.
    Run {
        /// The task: its name in `tactotum list`, or the beginning of it.
        task: String,
        /// Do not wait until it is done.
        #[arg(long)]
        no_wait: bool,
    },
    /// Stop what is running, or one run.
    Stop {
        /// The run: its name in `tactotum log`. Without it, all of them.
        run: Option<String>,
    },
    /// Answer a run that asks whether it may do something.
    Answer {
        /// Whether it may.
        answer: YesNo,
        /// Which run. Not needed if only one asks.
        run: Option<String>,
    },
    /// What is due next.
    Next {
        /// Look so many days ahead.
        #[arg(long, default_value_t = 7)]
        days: u32,
    },
    /// Leave a task out: the next time, the next few times, or on a day.
    Skip {
        /// The task: its name in `tactotum list`, or the beginning of it.
        task: String,
        /// A number (`3` for the next three times), a day (`tomorrow`, `friday`, `28 December`) or one time (`friday at
        /// 7:30`). Without it, the next time.
        which: Vec<String>,
        /// Whatever is due until midnight.
        #[arg(long, conflicts_with = "which")]
        today: bool,
    },
    /// Put the next time of a task off.
    Later {
        /// The task: its name in `tactotum list`, or the beginning of it.
        task: String,
        /// By so many minutes. Without it, as in the settings.
        minutes: Option<u32>,
    },
    /// Take back what was said with `skip` or `later`.
    Unskip {
        /// The task: its name in `tactotum list`, or the beginning of it.
        task: String,
        /// Only on this day or at this time. Without it, all of it.
        which: Vec<String>,
    },
    /// Start nothing by itself from now on.
    Pause {
        /// Go on by itself then: `friday` (when the day begins), `18:00`, `2 January at noon`.
        #[arg(long, value_name = "WHEN", num_args = 1..)]
        until: Vec<String>,
    },
    /// Start tasks by themselves again.
    Resume,

    /// What was done: the latest runs, those of a task, or one run with all its steps.
    Log {
        /// A task, a run, or `last`.
        what: Option<String>,
        /// Show so many.
        #[arg(long, default_value_t = 20)]
        limit: u32,
    },
    /// What went wrong was seen. `next` and `list` do not begin with it any more.
    Seen {
        /// The run: its name in `tactotum log`. Without it, all of them.
        run: Option<String>,
    },
    /// Watch the film of a run.
    Film {
        /// A run, or a task, whose last run is taken. Without it, the last run of all.
        what: Option<String>,
        /// Only print where it is.
        #[arg(long)]
        path: bool,
    },
    /// Do not throw a run away after a few days.
    Keep {
        /// The run: its name in `tactotum log`, or `last`.
        run: String,
        /// Throw it away when its time has come after all.
        #[arg(long)]
        no: bool,
    },
    /// Throw a run away now, with its film.
    Discard {
        /// The run: its name in `tactotum log`, or `last`.
        run: String,
    },
    /// Forget how a task was done. The next run works it out again.
    Forget {
        /// The task: its name in `tactotum list`, or the beginning of it.
        task: String,
    },

    /// The phones that are connected.
    Phones,
    /// Phones in the Wi-Fi that can be paired or connected.
    Nearby,
    /// Pair with a phone by Wi-Fi. Asks for the code that the phone shows.
    Pair {
        /// Address and port, as the phone shows them beside the code.
        address: String,
    },
    /// Connect to a phone by Wi-Fi.
    Connect {
        /// Address and port.
        address: String,
    },
    /// Give up a connection by Wi-Fi.
    Disconnect {
        /// Which phone. Not needed if there is only one.
        phone: Option<String>,
    },
    /// The code with which a phone is unlocked. It is kept in the keyring of the desktop.
    #[command(subcommand)]
    UnlockCode(UnlockCode),
    /// The apps on a phone, and which of them are out of bounds.
    Apps {
        /// Which phone. Not needed if there is only one.
        phone: Option<String>,
    },
    /// Show how something is done on the phone, and make a task of it.
    Learn {
        /// Which phone. Not needed if there is only one.
        phone: Option<String>,
    },

    /// What tasks remember. Without a name, all notebooks.
    Notebook {
        /// Its name.
        name: Option<String>,
        /// Open it in your editor.
        #[arg(long)]
        edit: bool,
        /// Show the earlier versions instead.
        #[arg(long, conflicts_with = "edit")]
        versions: bool,
        /// Put an earlier version back: its number in `--versions`.
        #[arg(long, value_name = "NUMBER", conflicts_with_all = ["edit", "versions"])]
        restore: Option<usize>,
        /// Delete it with its journal.
        #[arg(long, conflicts_with_all = ["edit", "versions", "restore"])]
        delete: bool,
    },
    /// What happened in each run of a task that remembers.
    Journal {
        /// The name of its notebook.
        name: String,
        /// Search for this.
        search: Option<String>,
        /// Show so many.
        #[arg(long, default_value_t = 10)]
        limit: u32,
    },

    /// The models that can be asked. Without a command, those of all services.
    Models {
        #[command(subcommand)]
        command: Option<Models>,
    },
    /// The keys of model services, kept in the keyring of the desktop.
    #[command(subcommand)]
    Key(Key),
    /// Show the settings, show one, or change one: `tactotum settings keep_days 7`.
    Settings {
        /// Its name, as this command lists it.
        key: Option<String>,
        /// The new value.
        value: Option<String>,
        /// Open the file in your editor.
        #[arg(long, conflicts_with_all = ["key", "value"])]
        edit: bool,
    },

    /// Look whether everything that is needed is there, and say what to do.
    Doctor,
    /// The service that does the work. Without a command, run it here.
    Service {
        #[command(subcommand)]
        command: Option<Service>,
        /// Use a made-up phone and a made-up model.
        #[arg(long, hide = true)]
        pretend: bool,
    },
    /// Let Claude and other assistants use the phone (Model Context Protocol, on standard input and output).
    Mcp {
        /// They may send and publish things without asking you.
        #[arg(long)]
        may_send: bool,
        /// They may delete things without asking you.
        #[arg(long)]
        may_delete: bool,
    },
    /// Delete everything that Tactotum has stored, and the program. Says first what that is, and asks.
    Uninstall {
        /// Do not ask.
        #[arg(long)]
        yes: bool,
    },
    /// Print what a shell needs to complete these commands.
    Completions {
        /// For which one.
        shell: clap_complete::Shell,
    },
    /// Write the manual pages into a folder.
    #[command(hide = true)]
    Manual {
        /// Which one.
        folder: std::path::PathBuf,
    },
}

/// How to do something.
#[derive(Debug, Args, Default)]
pub struct How {
    /// On which phone. Not needed if there is only one.
    #[arg(long, value_name = "PHONE")]
    pub phone: Option<String>,
    /// What it may do without asking.
    #[arg(long, value_delimiter = ',', value_name = "WHAT")]
    pub may: Option<Vec<May>>,
    /// Use only these apps: their packages, as `tactotum apps` lists them.
    #[arg(long, value_delimiter = ',', value_name = "APPS")]
    pub apps: Option<Vec<String>>,
    /// Give up after so many minutes.
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..=600))]
    pub minutes: Option<u32>,
    /// Whether to film it, and to keep pictures of its steps.
    #[arg(long, value_name = "YES/NO")]
    pub film: Option<YesNo>,
    /// Which set of models from the settings to use.
    #[arg(long, value_name = "SET")]
    pub models: Option<String>,
}

/// What a task is.
#[derive(Debug, Args, Default)]
pub struct What {
    /// When, in plain English: "weekdays at 7:30". Without it, only when you start it.
    #[arg(long, value_name = "WHEN")]
    pub when: Option<String>,
    /// What to call it.
    #[arg(long)]
    pub title: Option<String>,
    /// What it remembers: `off`, `own`, or the name of a notebook that several tasks share.
    #[arg(long, value_name = "NOTEBOOK")]
    pub memory: Option<String>,
    /// What to do if somebody is using the phone.
    #[arg(long, value_name = "WHAT")]
    pub in_use: Option<InUse>,
    #[command(flatten)]
    pub how: How,
}

/// Things that it asks about otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum May {
    /// Send and publish things that others see.
    Send,
    /// Delete, uninstall and reset things.
    Delete,
    /// Neither. For taking it back.
    Nothing,
}

/// What to do if somebody is using the phone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum InUse {
    /// Wait until they have finished.
    Wait,
    /// Leave it out this time.
    Skip,
    /// Do it all the same.
    Run,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum YesNo {
    Yes,
    No,
}

#[derive(Debug, Subcommand)]
pub enum UnlockCode {
    /// Keep the code of a phone. Asks for it.
    Set {
        /// Which phone. Not needed if there is only one.
        phone: Option<String>,
        /// What it is.
        #[arg(long, value_enum, default_value_t = CodeKind::Pin)]
        kind: CodeKind,
    },
    /// Forget the code of a phone.
    Forget {
        /// Which phone. Not needed if there is only one.
        phone: Option<String>,
    },
    /// Lock the phone and unlock it again, to see whether it works.
    Try {
        /// Which phone. Not needed if there is only one.
        phone: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CodeKind {
    /// Digits.
    Pin,
    /// Anything that can be typed.
    Password,
    /// The dots in order, counted from 1 in the upper left corner: 1478.
    Pattern,
}

#[derive(Debug, Subcommand)]
pub enum Models {
    /// Use a model from now on.
    Choose {
        /// The name of its service in the settings, such as `ollama`.
        service: String,
        /// What the service calls it.
        model: String,
        /// What it is for.
        #[arg(long = "for", value_enum, default_value_t = Role::Decide)]
        role: Role,
        /// The set that is changed. Tasks can choose between sets.
        #[arg(long, default_value = "usual")]
        set: String,
    },
    /// Ask a model something small, and say how long it took.
    Try {
        /// The name of its service in the settings, such as `ollama`.
        service: String,
        /// What the service calls it.
        model: String,
    },
}

/// What a model does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Role {
    /// Decides about the next step. It should be quick.
    Decide,
    /// Looks at pictures, if the first one cannot.
    See,
    /// Helps when the first one is stuck, and writes the notebooks. It may be slow.
    Think,
    /// Makes the journal searchable by meaning.
    Search,
}

#[derive(Debug, Subcommand)]
pub enum Key {
    /// Keep the key of a service. Asks for it.
    Set {
        /// The name of the service in the settings, such as `anthropic`.
        service: String,
    },
    /// Forget the key of a service.
    Forget {
        /// The name of the service in the settings.
        service: String,
    },
}

#[derive(Debug, Subcommand)]
pub enum Service {
    /// Run it here, in this terminal.
    Run,
    /// Let systemd start it whenever you log in.
    Install,
    /// Do not let systemd start it any more. Your tasks stay.
    Uninstall,
    /// How it is.
    Status,
    /// End it. What is running is stopped, and the phone is given back.
    Stop,
    /// End it and start it again.
    Restart,
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory as _;

    use super::*;

    #[test]
    fn the_commands_make_sense() {
        Arguments::command().debug_assert();
    }

    /// The words of a line in the docs, up to a comment or the next command.
    fn words(line: &str) -> Vec<String> {
        let (mut words, mut quoted) = (vec![String::new()], false);
        for letter in line.chars() {
            match letter {
                '"' => quoted = !quoted,
                ' ' if !quoted => words.push(String::new()),
                _ => words.last_mut().unwrap().push(letter),
            }
        }
        words.retain(|word| !word.is_empty());
        let end = words.iter().position(|word| ["#", "&&", ">", "|"].contains(&word.as_str()));
        words.truncate(end.unwrap_or(words.len()));
        words
    }

    #[test]
    fn every_command_in_the_docs_exists() {
        let mut found = 0;
        for page in [
            include_str!("../../../docs/cli.md"),
            include_str!("../../../docs/install.md"),
            include_str!("../../../docs/mcp.md"),
            include_str!("../../../docs/memory.md"),
            include_str!("../../../docs/schedules.md"),
            include_str!("../../../docs/service.md"),
            include_str!("../../../docs/tasks.md"),
        ] {
            for line in page.lines().filter_map(|line| line.trim().strip_prefix("$ tactotum ")) {
                found += 1;
                let words = std::iter::once("tactotum".to_owned()).chain(words(line));
                if let Err(error) = Arguments::try_parse_from(words) {
                    panic!("{line}: {error}");
                }
            }
        }
        assert!(found > 30, "only {found}");
    }

    #[test]
    fn no_secret_can_be_typed_as_an_argument() {
        // Whoever looks at the list of processes would see it.
        fn look(command: &clap::Command) {
            for argument in command.get_arguments() {
                let name = argument.get_id().as_str();
                assert!(
                    !["key", "code", "pin", "password", "secret"].contains(&name)
                        || command.get_name() == "settings"
                );
            }
            command.get_subcommands().for_each(look);
        }
        look(&Arguments::command());
    }
}
