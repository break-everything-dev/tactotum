//! Running things, and what came of it.

use tactotum_core::run::{Outcome, Run, RunId};
use tactotum_core::task::{Task, WhenInUse};
use tactotum_core::text::plain;
use tactotum_protocol::{News, Question, Reply, Request, RunCard, just_once};

use super::{Desk, Done, agree, confirm, find_task, strange};
use crate::arguments::{How, YesNo};
use crate::client::Trouble;
use crate::show;

impl Desk {
    pub async fn do_once(&mut self, instructions: String, how: How, now: bool, no_wait: bool) -> Done {
        let mut task = just_once(&instructions, None);
        self.apply_how(&mut task, how).await?;
        if !now && let Some(wish) = self.time_in(&instructions, true).await? {
            if self.json || !show::somebody_is_there() {
                return Err(Trouble::new(
                    "“do” does things now, and this is for another time.",
                    "Use “tactotum add”, or say --now.",
                ));
            }
            if agree("Do it then, and not now?") {
                let (instructions, when) = (wish.instructions, wish.when);
                return self.save(Task { instructions, when, in_use: WhenInUse::Wait, ..task }).await;
            }
        }
        self.start(Request::Do { task }, no_wait).await
    }

    pub async fn run_now(&mut self, task: &str, no_wait: bool) -> Done {
        let task = self.task(task).await?.task.id;
        self.start(Request::RunNow { task }, no_wait).await
    }

    async fn start(&mut self, request: Request, no_wait: bool) -> Done {
        if !no_wait {
            self.client.ask(Request::Subscribe).await?;
        }
        let Reply::Started(run) = self.client.ask(request).await? else { return Err(strange()) };
        if no_wait {
            if self.json {
                show::json(&run);
            } else {
                show::line(&run.0);
            }
            return Ok(());
        }
        self.follow(&run).await
    }

    /// Shows what a run does until it is over. Ctrl+C stops it.
    async fn follow(&mut self, run: &RunId) -> Done {
        let mut stopped = false;
        loop {
            let news = tokio::select! {
                news = self.client.next_news() => news?,
                _ = tokio::signal::ctrl_c() => {
                    if std::mem::replace(&mut stopped, true) {
                        // Whoever insists does not want to wait until the phone has been given back.
                        return Err(Trouble::NotDone);
                    }
                    show::aside("Stopping. The phone is given back first.");
                    self.client.send(Request::Stop { run: run.clone() }).await?;
                    continue;
                }
            };
            if self.json && about(&news) == Some(run) {
                show::json_line(&news);
            }
            match news {
                News::Busy { run: other, what } if other == *run && !self.json => {
                    show::aside(format!("     {what}"));
                }
                News::Step { run: other, step } if other == *run && !self.json => {
                    show::line(show::step(&step));
                }
                News::Asks(question) if question.run == *run => self.pass_on(&question).await?,
                News::Ended(ended) if ended.id == *run => return self.report(&ended).await,
                _ => {}
            }
        }
    }

    /// Asks whoever sits here. If nobody does, the notice on the desktop may still be answered.
    async fn pass_on(&mut self, question: &Question) -> Done {
        if self.json || !show::somebody_is_there() {
            return Ok(());
        }
        let what = plain(&question.what, 200);
        // The terminal can only be read by blocking, and the service waits patiently.
        let yes =
            tokio::task::spawn_blocking(move || confirm(&format!("It wants to: {what}. May it?"))).await;
        let answer = Request::Answer { run: question.run.clone(), yes: yes.unwrap_or(false) };
        // Somebody else may have been quicker, or the time was up.
        match self.client.ask(answer).await {
            Err(Trouble::Failed(_)) | Ok(_) => Ok(()),
            Err(trouble) => Err(trouble),
        }
    }

    async fn report(&mut self, run: &Run) -> Done {
        if !self.json {
            self.has_been_seen(run).await?;
            let (word, why) = show::outcome(run.outcome.as_ref());
            show::line(format!("{}{}. {why}", word[..1].to_uppercase(), &word[1..]));
        }
        if matches!(run.outcome, Some(Outcome::Done(_))) { Ok(()) } else { Err(Trouble::NotDone) }
    }

    /// Whoever has it before their eyes need not be told once more.
    async fn has_been_seen(&mut self, run: &Run) -> Done {
        if run.outcome.as_ref().is_some_and(Outcome::wants_attention) && show::somebody_reads() {
            self.client.ask(Request::Seen { run: Some(run.id.clone()) }).await?;
        }
        Ok(())
    }

    pub async fn seen(&mut self, run: Option<String>) -> Done {
        let run = match run {
            Some(run) => Some(self.run_card(&run).await?.run.id),
            None => None,
        };
        self.just_do(Request::Seen { run }, "It is not shown any more. “tactotum log” still has it.").await
    }

    pub async fn stop(&mut self, run: Option<String>) -> Done {
        if let Some(run) = run {
            return self.just_do(Request::Stop { run: RunId(run) }, "Stopped.").await;
        }
        let Reply::Status(status) = self.client.ask(Request::Status).await? else { return Err(strange()) };
        if status.running.is_empty() {
            return Err(Trouble::new("Nothing is running.", None));
        }
        for card in status.running {
            self.client.ask(Request::Stop { run: card.run.id }).await?;
        }
        if !self.json {
            show::line("Stopped.");
        }
        Ok(())
    }

    pub async fn answer(&mut self, answer: YesNo, run: Option<String>) -> Done {
        let run = if let Some(run) = run {
            RunId(run)
        } else {
            let Reply::Status(status) = self.client.ask(Request::Status).await? else {
                return Err(strange());
            };
            match status.questions.as_slice() {
                [only] => only.run.clone(),
                [] => return Err(Trouble::new("Nobody has asked anything.", None)),
                _ => return Err(Trouble::new("Several runs are asking.", "Say which one is meant.")),
            }
        };
        self.just_do(Request::Answer { run, yes: answer == YesNo::Yes }, "Answered.").await
    }

    pub async fn log(&mut self, what: Option<String>, limit: u32) -> Done {
        let task = match what {
            None => None,
            Some(what) if what == "last" || looks_like_a_run(&what) => {
                let card = self.run_card(&what).await?;
                if self.json {
                    show::json(&card);
                } else {
                    show::run(&card);
                    self.has_been_seen(&card.run).await?;
                }
                return Ok(());
            }
            Some(what) => Some(self.task(&what).await?.task.id),
        };
        let runs = self.runs(task, limit).await?;
        if self.json {
            show::json(&runs);
        } else if runs.is_empty() {
            show::line("Nothing has run yet, or it was thrown away already.");
        } else {
            show::table(&runs.iter().map(show::run_row).collect::<Vec<_>>());
        }
        Ok(())
    }

    async fn runs(
        &mut self,
        task: Option<tactotum_core::task::TaskId>,
        limit: u32,
    ) -> Result<Vec<Run>, Trouble> {
        match self.client.ask(Request::Runs { task, limit, before: None }).await? {
            Reply::Runs(runs) => Ok(runs),
            _ => Err(strange()),
        }
    }

    /// A run by its name, `last`, or the last one of a task.
    async fn run_card(&mut self, what: &str) -> Result<RunCard, Trouble> {
        let run = if looks_like_a_run(what) {
            RunId(what.to_owned())
        } else {
            let task =
                if what == "last" { None } else { Some(find_task(&self.tasks().await?, what)?.task.id) };
            let last = self.runs(task, 1).await?.into_iter().next();
            last.ok_or_else(|| Trouble::new("Nothing has run yet, or it was thrown away already.", None))?.id
        };
        match self.client.ask(Request::Run { run }).await? {
            Reply::Run(card) => Ok(*card),
            _ => Err(strange()),
        }
    }

    pub async fn film(&mut self, what: Option<String>, path: bool) -> Done {
        let card = self.run_card(what.as_deref().unwrap_or("last")).await?;
        let Some(film) = card.film else {
            return Err(Trouble::new(
                "There is no film of this run.",
                "Films can be switched on for each task: “tactotum change TASK --film yes”.",
            ));
        };
        if self.json {
            show::json(&film);
        } else if path {
            show::line(film);
        } else {
            let player = std::process::Command::new("xdg-open").arg(&film).status();
            if !player.is_ok_and(|status| status.success()) {
                return Err(Trouble::new(format!("No player could be started. The film is at {film}"), None));
            }
        }
        Ok(())
    }

    pub async fn keep(&mut self, run: &str, keep: bool) -> Done {
        let said = if keep {
            "This run is kept for good."
        } else {
            "This run is thrown away when its time has come."
        };
        let run = self.run_card(run).await?.run.id;
        self.just_do(Request::Keep { run, keep }, said).await
    }

    pub async fn discard(&mut self, run: &str) -> Done {
        let run = self.run_card(run).await?.run.id;
        self.just_do(Request::DeleteRun { run }, "Thrown away.").await
    }
}

/// `20261227-193000-123`. No task is called like that, unless somebody insists.
fn looks_like_a_run(what: &str) -> bool {
    what.len() == 19 && what.chars().all(|letter| letter.is_ascii_digit() || letter == '-')
}

/// Which run it is about.
fn about(news: &News) -> Option<&RunId> {
    match news {
        News::Busy { run, .. } | News::Step { run, .. } | News::Answered { run } => Some(run),
        News::Asks(question) => Some(&question.run),
        News::Began(run) | News::Ended(run) => Some(&run.id),
        _ => None,
    }
}
