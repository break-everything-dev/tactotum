//! What the pretend service remembers, and what it says to every request.

use jiff::{Timestamp, ToSpan as _};
use tactotum_core::phone::{App, Presence};
use tactotum_core::run::{Outcome, Run, RunId};
use tactotum_core::screen::Size;
use tactotum_core::settings::Settings;
use tactotum_core::task::{Memory, TaskId};
use tactotum_protocol::{
    AppCard, Due, Failure, Finding, Health, ModelCard, NearbyPhone, News, NotebookVersion, PhoneCard,
    Question, Reply, Request, RunCard, SettingsCard, Shown, Skip, Status, TaskCard, VERSION, Wish,
};

use super::made_up::{Book, PHONE};
use crate::model::schedule::reading;
use crate::model::time::Now;

type Answer = Result<Reply, Failure>;

/// Everything that the pretend service knows.
#[derive(Debug, Clone)]
pub struct State {
    pub now: Now,
    pub phones: Vec<PhoneCard>,
    pub nearby: Vec<NearbyPhone>,
    pub tasks: Vec<TaskCard>,
    /// The oldest first; those that are still going on have no end.
    pub runs: Vec<RunCard>,
    pub questions: Vec<Question>,
    pub notebooks: Vec<Book>,
    pub settings: SettingsCard,
    pub problems: Vec<Failure>,
    pub paused: bool,
    pub paused_until: Option<Timestamp>,
    /// Runs that went wrong and that nobody has looked at.
    pub attention: Vec<RunId>,
    /// The phone is dark and locked.
    pub asleep: bool,
    /// Times that are left out, and those that are put off until then.
    skipped: Vec<(TaskId, Timestamp)>,
    moved: Vec<(TaskId, Timestamp)>,
}

impl State {
    /// Somebody who has only just begun.
    pub fn empty(now: Now) -> Self {
        Self {
            now,
            phones: Vec::new(),
            nearby: Vec::new(),
            tasks: Vec::new(),
            runs: Vec::new(),
            questions: Vec::new(),
            notebooks: Vec::new(),
            settings: SettingsCard {
                settings: Settings::default(),
                keys: Vec::new(),
                keyring: true,
                tasks_folder: "~/.config/tactotum/tasks".into(),
                films_bytes: 0,
            },
            problems: Vec::new(),
            paused: false,
            paused_until: None,
            attention: Vec::new(),
            asleep: false,
            skipped: Vec::new(),
            moved: Vec::new(),
        }
    }

    /// What is due until the end of tomorrow, or as many days as somebody asks for.
    pub fn upcoming(&self, days: u32) -> Vec<Due> {
        let end = self.now.today().saturating_add(i64::from(days).days());
        let mut upcoming = Vec::new();
        for card in self.tasks.iter().filter(|card| card.task.enabled) {
            let times = reading(&card.task.when, &self.now).next.into_iter();
            for (place, at) in times.take_while(|at| self.now.day_of(*at) < end).enumerate() {
                let moved = self.moved.iter().find(|(task, _)| place == 0 && *task == card.task.id);
                upcoming.push(Due {
                    task: card.task.id.clone(),
                    title: card.task.title.clone(),
                    at: moved.map_or(at, |(_, to)| *to),
                    skipped: self.skipped.contains(&(card.task.id.clone(), at)),
                    moved_from: moved.map(|_| at),
                });
            }
        }
        upcoming.sort_by_key(|due| due.at);
        upcoming
    }

    fn status(&self) -> Status {
        Status {
            phones: self.phones.clone(),
            running: self.runs.iter().filter(|run| run.run.ended.is_none()).cloned().collect(),
            next: self.upcoming(2).into_iter().take(5).collect(),
            problems: self.problems.clone(),
            questions: self.questions.clone(),
            paused: self.paused,
            paused_until: self.paused_until,
            attention: self.unseen(),
        }
    }

    /// What went wrong and has not been looked at, the newest first.
    fn unseen(&self) -> Vec<Run> {
        let runs = self.runs.iter().filter(|card| self.attention.contains(&card.run.id));
        let mut runs: Vec<_> = runs.map(|card| card.run.clone()).collect();
        runs.sort_by_key(|run| std::cmp::Reverse(run.started));
        runs
    }

    /// Leaves out what is due next, as often as somebody has said, or everything today.
    fn leave_out(&mut self, task: &TaskId, how: &Skip) {
        let today = self.now.today();
        let due =
            self.upcoming(60).into_iter().filter(|due| due.task == *task && !due.skipped).map(|due| due.at);
        let times: Vec<_> = match how {
            Skip::At(at) => vec![*at],
            Skip::Today => due.filter(|at| self.now.day_of(*at) == today).collect(),
            Skip::Next(times) => due.take(*times as usize).collect(),
        };
        self.skipped.extend(times.into_iter().map(|at| (task.clone(), at)));
    }

    /// Ends a run, if it is still going on.
    pub fn end(&mut self, run: &RunId, outcome: Outcome) -> Vec<News> {
        self.questions.retain(|question| question.run != *run);
        let now = self.now.at;
        let going_on = self.runs.iter_mut().find(|card| card.run.id == *run && card.run.ended.is_none());
        let Some(card) = going_on else { return Vec::new() };
        card.run.ended = Some(now);
        card.run.outcome = Some(outcome);
        vec![News::Answered { run: run.clone() }, News::Ended(Box::new(card.run.clone()))]
    }

    fn begin(&mut self, task: Option<TaskId>, title: &str) -> (Answer, Vec<News>) {
        let number = self.runs.iter().filter_map(|run| run.run.id.0.parse::<u32>().ok()).max().unwrap_or(0);
        let run = Run {
            id: RunId(format!("{:04}", number + 1)),
            task,
            title: title.into(),
            instructions: title.into(),
            phone: tactotum_core::phone::PhoneId(PHONE.into()),
            started: self.now.at,
            ended: None,
            outcome: None,
            effort: tactotum_core::run::Effort::default(),
            film: true,
            models: Vec::new(),
        };
        let news = vec![
            News::Began(Box::new(run.clone())),
            News::Busy { run: run.id.clone(), what: "Unlocking the phone".into() },
        ];
        let id = run.id.clone();
        self.runs.push(RunCard {
            run,
            steps: Vec::new(),
            end_picture: true,
            film: None,
            kept: false,
            until: None,
        });
        (Ok(Reply::Started(id)), news)
    }

    /// The answer, and what everybody hears afterwards.
    pub fn react(&mut self, request: Request) -> (Answer, Vec<News>) {
        let answer = match request {
            Request::Hello { version: VERSION } => {
                Reply::Hello { version: VERSION, program: env!("CARGO_PKG_VERSION").into() }
            }
            Request::Hello { version } => {
                return (missing(&format!("This service speaks version {VERSION}, not {version}.")), vec![]);
            }
            Request::Subscribe | Request::Status => Reply::Status(Box::new(self.status())),
            Request::Pause { paused, until } => {
                (self.paused, self.paused_until) = (paused, until);
                return (Ok(Reply::Done), vec![News::Paused { paused, until }]);
            }
            Request::Seen { run } => {
                self.attention.retain(|other| run.as_ref().is_some_and(|run| run != other));
                return (Ok(Reply::Done), vec![News::Attention(self.unseen())]);
            }
            Request::ReadWish { text } => Reply::Wish(self.wish(&text)),
            Request::Phones => Reply::Phones(self.phones.clone()),
            Request::Nearby => Reply::Nearby(self.nearby.clone()),
            Request::Presence { .. } => Reply::Presence(Presence {
                awake: !self.asleep,
                locked: self.asleep,
                idle_seconds: Some(2400),
                in_call: false,
                battery: 81,
                charging: true,
                size: Size { width: 1080, height: 2400 },
            }),
            Request::Apps { .. } => Reply::Apps(apps()),
            Request::Tasks => Reply::Tasks(self.tasks.clone()),
            Request::Upcoming { days } => Reply::Upcoming(self.upcoming(days)),
            Request::ReadSchedule { when } => Reply::Reading(reading(&when, &self.now)),
            Request::Runs { task, limit, before } => {
                let wanted = |run: &&RunCard| {
                    task.as_ref().is_none_or(|task| run.run.task.as_ref() == Some(task))
                        && before.as_ref().is_none_or(|before| run.run.started < self.started(before))
                };
                let mut runs: Vec<_> = self.runs.iter().filter(wanted).map(|run| run.run.clone()).collect();
                runs.sort_by_key(|run| std::cmp::Reverse(run.started));
                runs.truncate(limit as usize);
                Reply::Runs(runs)
            }
            Request::Run { run } => match self.runs.iter().find(|card| card.run.id == run) {
                Some(card) => Reply::Run(Box::new(card.clone())),
                None => return (missing("This run has been thrown away."), vec![]),
            },
            Request::Notebooks => {
                Reply::Notebooks(self.notebooks.iter().map(|book| book.card.clone()).collect())
            }
            Request::Versions { name } => {
                Reply::Versions(self.book(&name).map(|book| book.versions.clone()).unwrap_or_default())
            }
            Request::Journal { name, search, limit } => {
                let journal = self.book(&name).map(|book| book.journal.clone()).unwrap_or_default();
                let found = journal.into_iter().filter(|entry| {
                    search
                        .split_whitespace()
                        .all(|word| entry.text.to_lowercase().contains(&word.to_lowercase()))
                });
                Reply::Journal(found.take(limit as usize).collect())
            }
            Request::Examine => Reply::Findings(examined()),
            Request::InterpretSchedule { when } if when.contains("cat") => {
                return (missing("The model does not know either when that is."), vec![]);
            }
            Request::InterpretSchedule { .. } => Reply::Reading(reading("weekdays at 7:30", &self.now)),
            Request::Settings => Reply::Settings(Box::new(self.settings.clone())),
            Request::Models { service } if service == "ollama" => Reply::Models(ollama()),
            Request::Models { .. } => Reply::Models(vec![
                ModelCard { model: "large-1".into(), sees: Some(true), bytes: None, note: None },
                ModelCard { model: "quick-1".into(), sees: Some(false), bytes: None, note: None },
            ]),
            Request::TryModel(choice) if choice.model.is_empty() => {
                return (missing("No model has been chosen."), vec![]);
            }
            Request::TryModel(choice) => Reply::Tried {
                millis: 1240,
                sees: !choice.model.contains("quick") && !choice.model.contains("4b"),
            },
            other => return self.change(other),
        };
        (Ok(answer), vec![])
    }

    /// Requests that change something, or have something done.
    #[allow(clippy::too_many_lines)] // One line or two for each of them.
    fn change(&mut self, request: Request) -> (Answer, Vec<News>) {
        let next = |state: &Self| News::Next(state.upcoming(2));
        let mut news = Vec::new();
        match request {
            Request::RunNow { task } => {
                let title =
                    self.tasks.iter().find(|card| card.task.id == task).map(|card| card.task.title.clone());
                return self.begin(Some(task), &title.unwrap_or_default());
            }
            Request::Do { task } => return self.begin(None, &task.instructions),
            Request::Stop { run } => news = self.end(&run, Outcome::Stopped("You pressed stop.".into())),
            Request::Answer { run, yes } => {
                self.questions.retain(|question| question.run != run);
                if yes {
                    news.push(News::Answered { run: run.clone() });
                    news.push(News::Busy { run, what: "Tapping “Send”".into() });
                } else {
                    news = self.end(&run, Outcome::Declined("You did not want it sent.".into()));
                }
            }
            Request::Skip { task, how } => {
                self.leave_out(&task, &how);
                news.push(next(self));
            }
            Request::Later { task, minutes } => {
                let by = minutes.unwrap_or(self.settings.settings.later_minutes);
                let from = self.upcoming(7).into_iter().find(|due| due.task == task).map(|due| due.at);
                self.moved.retain(|(other, _)| *other != task);
                if let Some(from) = from {
                    self.moved.push((task, from + i64::from(by).minutes()));
                }
                news.push(next(self));
            }
            Request::Unskip { task, at } => {
                self.skipped.retain(|(other, when)| *other != task || at.is_some_and(|at| at != *when));
                self.moved.retain(|(other, _)| *other != task);
                news.push(next(self));
            }
            Request::SaveTask(task) => return self.save(task),
            Request::DeleteTask { task } => {
                self.tasks.retain(|card| card.task.id != task);
                news.push(News::Tasks);
            }
            Request::ForgetRoute { task } => {
                for card in self.tasks.iter_mut().filter(|card| card.task.id == task) {
                    card.route.clear();
                }
                news.push(News::Tasks);
            }
            Request::Keep { run, keep } => {
                let until = self.now.at + 72.hours();
                for card in self.runs.iter_mut().filter(|card| card.run.id == run) {
                    card.kept = keep;
                    card.until = (!keep).then_some(until);
                }
            }
            Request::DeleteRun { run } => self.runs.retain(|card| card.run.id != run),
            Request::StartShowing { .. } | Request::CancelShowing { .. } | Request::StopShowing { .. } => {
                return self.show(&request);
            }
            Request::SaveSettings(settings) => {
                self.settings.settings = *settings;
                news.push(News::Settings);
            }
            Request::SetKey { service, .. } => {
                self.settings.keys.push(service);
                news.push(News::Settings);
            }
            Request::ForgetKey { service } => {
                self.settings.keys.retain(|key| *key != service);
                news.push(News::Settings);
            }
            Request::SetCode { .. } | Request::ForgetCode { .. } => {
                for card in &mut self.phones {
                    card.has_code = matches!(request, Request::SetCode { .. });
                }
                news.push(News::Phones(self.phones.clone()));
            }
            Request::Pair { code, .. } if code != "123456" => {
                return (missing("The phone did not accept the code. It shows a new one each time."), vec![]);
            }
            Request::Pair { .. } | Request::Connect { .. } => {
                self.phones = vec![super::made_up::phone(tactotum_core::phone::Reach::Ready)];
                news.push(News::Phones(self.phones.clone()));
            }
            Request::Disconnect { .. } => {
                self.phones.clear();
                news.push(News::Phones(Vec::new()));
            }
            Request::WriteNotebook(notebook) => {
                let at = self.now.at;
                if let Some(book) =
                    self.notebooks.iter_mut().find(|book| book.card.notebook.name == notebook.name)
                {
                    let version = NotebookVersion { at, run: None, text: notebook.text.clone() };
                    book.versions.insert(0, version);
                    book.card.notebook = notebook;
                    book.card.changed = Some(at);
                }
                news.push(News::Notebooks);
            }
            Request::DeleteNotebook { name } => {
                self.notebooks.retain(|book| book.card.notebook.name != name);
                news.push(News::Notebooks);
            }
            Request::Wake { .. } => self.asleep = false,
            Request::Lock { .. } => self.asleep = true,
            // Touching, trying to unlock and whatever else leaves no trace here.
            _ => {}
        }
        (Ok(Reply::Done), news)
    }

    fn show(&mut self, request: &Request) -> (Answer, Vec<News>) {
        let showing = matches!(request, Request::StartShowing { .. });
        for card in &mut self.phones {
            card.showing = showing;
        }
        let mut news = vec![News::Phones(self.phones.clone())];
        if let Request::StartShowing { phone } = request {
            let saw = |what: &str| News::Saw { phone: phone.clone(), what: what.into() };
            news.extend(SHOWN.map(saw));
        }
        let answer =
            if matches!(request, Request::StopShowing { .. }) { Reply::Shown(shown()) } else { Reply::Done };
        (Ok(answer), news)
    }

    fn save(&mut self, mut task: tactotum_core::task::Task) -> (Answer, Vec<News>) {
        if task.instructions.trim().is_empty() {
            return (missing("There is nothing to do in this task."), vec![]);
        }
        if task.id.0.is_empty() {
            task.id = TaskId(task.title.to_lowercase().replace(' ', "-"));
        }
        if let Memory::Shared(name) = &mut task.memory {
            *name = name.trim().to_owned();
        }
        let old = self.tasks.iter().position(|card| card.task.id == task.id);
        let mut card = TaskCard {
            reading: reading(&task.when, &self.now),
            route: Vec::new(),
            last: None,
            usual_seconds: None,
            problem: None,
            task,
        };
        if let Some(place) = old {
            let before = &self.tasks[place];
            card.last.clone_from(&before.last);
            card.usual_seconds = before.usual_seconds;
            if before.task.instructions == card.task.instructions {
                card.route.clone_from(&before.route);
            }
            self.tasks[place] = card.clone();
        } else {
            self.tasks.push(card.clone());
        }
        (Ok(Reply::Task(Box::new(card))), vec![News::Tasks])
    }

    /// Knows a time only at the end of a sentence, which is enough here.
    fn wish(&self, text: &str) -> Wish {
        let words: Vec<&str> = text.split_whitespace().collect();
        let mut from = (1..words.len()).map(|from| (words[..from].join(" "), words[from..].join(" ")));
        let found = from.find_map(|(instructions, when)| {
            let reading = reading(&when, &self.now);
            let sure = reading.problem.is_none() && !reading.plain.is_empty();
            sure.then_some(Wish { instructions, when, reading })
        });
        found.unwrap_or_else(|| Wish { instructions: text.into(), ..Wish::default() })
    }

    fn book(&self, name: &str) -> Option<&Book> {
        self.notebooks.iter().find(|book| book.card.notebook.name == name)
    }

    fn started(&self, run: &RunId) -> Timestamp {
        self.runs.iter().find(|card| card.run.id == *run).map_or(Timestamp::MIN, |card| card.run.started)
    }
}

const SHOWN: [&str; 4] =
    ["Opened Tonic", "Tapped “Search”", "Wrote “morning piano”", "Tapped the first song in the list"];

fn shown() -> Shown {
    Shown {
        title: "Play some morning music".into(),
        instructions: "Open Tonic, search for “morning piano” and play the first song that is found.".into(),
        steps: SHOWN.map(Into::into).into(),
        doubts: vec![
            "Is it always the first song, or this one: “Harbour at Dawn”?".into(),
            "The volume was not touched. Should it be set?".into(),
        ],
        draft: TaskId("shown-1".into()),
    }
}

fn apps() -> Vec<AppCard> {
    let card = |package: &str, label: &str, why: Option<&str>, only_suspected| AppCard {
        app: App { package: format!("com.example.{package}"), label: label.into(), ..App::default() },
        out_of_bounds: why.map(Into::into),
        only_suspected,
    };
    vec![
        card("bank", "First Harbour Bank", Some("it is known to deal with money"), false),
        card("bazaar", "Bazaar", None, false),
        card("chatter", "Chatter", None, false),
        card("coins", "Coin Collector", Some("its name sounds like money (“coin”)"), true),
        card("gems", "Little Grove", None, false),
        card("lumen", "Lumen", None, false),
        card("mosaic", "Mosaic", None, false),
        card("tonic", "Tonic", None, false),
        card("wallet", "Pocket Wallet", Some("it is known to deal with money"), false),
    ]
}

fn ollama() -> Vec<ModelCard> {
    let card = |model: &str, sees, gigabytes: f64| ModelCard {
        model: model.into(),
        sees: Some(sees),
        bytes: Some((gigabytes * 1e9) as u64),
        // Nobody has tried a model that is only invented.
        note: None,
    };
    vec![card("example-vl:8b", true, 6.1), card("example:4b", false, 2.6), card("example-vl:12b", true, 8.1)]
}

fn examined() -> Vec<Finding> {
    let found = |what: &str, health, advice: Option<&str>| Finding {
        what: what.into(),
        health,
        advice: advice.map(Into::into),
    };
    vec![
        found("Pixel 9 is connected by cable", Health::Good, None),
        found("The keyring is open", Health::Good, None),
        found("example-vl:8b answers in 1.2 s and can see pictures", Health::Good, None),
    ]
}

fn missing(what: &str) -> Answer {
    Err(Failure { what: what.into(), hint: None })
}
