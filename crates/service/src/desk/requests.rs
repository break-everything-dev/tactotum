//! What clients ask for, and where it is done.

use std::sync::Arc;

use tactotum_core::schedule;
use tactotum_protocol::{Failure, News, Reply, Request, VERSION};

use super::phones::Touch;
use super::{Caller, Desk};
use crate::runner::Wish;
use crate::store::{failure, phone_trouble};

/// Nobody looks further ahead.
const DAYS_AHEAD: u32 = 370;
/// So many times are told at once, at most.
const MOST_TIMES: usize = 1000;

impl Desk {
    /// Answers a request. [`Request::Mirror`] is the business of the door.
    pub async fn ask(self: &Arc<Self>, request: Request, by: &Caller) -> Result<Reply, Failure> {
        let done = |()| Reply::Done;
        match request {
            Request::Hello { .. } => {
                Ok(Reply::Hello { version: VERSION, program: env!("CARGO_PKG_VERSION").to_owned() })
            }
            Request::Subscribe | Request::Status => Ok(Reply::Status(Box::new(self.status().await))),
            Request::Quit => {
                self.leave();
                Ok(Reply::Done)
            }
            Request::Pause { paused, until } => self.pause(paused, until).map(done),
            Request::Seen { run } => self.seen(run.as_ref()).map(done),

            Request::Phones => Ok(Reply::Phones(self.phone_cards().await)),
            Request::Nearby => self.nearby().await.map(Reply::Nearby),
            Request::Pair { address, code } => {
                self.world.phones.pair(&address, &code).await.map(done).map_err(phone_trouble)
            }
            Request::Connect { address } => {
                self.world.phones.connect(&address).await.map(done).map_err(phone_trouble)
            }
            Request::Disconnect { phone } => {
                self.world.phones.disconnect(&phone).await.map(done).map_err(phone_trouble)
            }
            Request::Presence { phone } => {
                let presence = self.handset(&phone).await?.presence().await;
                presence.map(Reply::Presence).map_err(|error| failure(error.to_string(), None))
            }
            Request::Apps { phone } => self.apps(&phone).await.map(Reply::Apps),
            Request::SetCode { phone, code } => self.set_code(&phone, &code).await.map(done),
            Request::ForgetCode { phone } => self.forget_code(&phone).await.map(done),
            Request::TryUnlock { phone } => self.try_unlock(&phone).await.map(done),
            Request::StartShowing { phone } => self.start_showing(&phone).await.map(done),
            Request::StopShowing { phone } => self.stop_showing(&phone).await.map(Reply::Shown),
            Request::CancelShowing { phone } => self.cancel_showing(&phone).await.map(done),
            Request::Mirror { .. } => Err(failure("this connection cannot show the screen", None)),
            Request::Touch { phone, gesture, seen, look, allowed } => {
                self.touch(&phone, Touch { gesture, seen, look, allowed }, by).await.map(done)
            }
            Request::Look { phone, picture } => self.look(&phone, picture).await,
            Request::Wake { phone } => self.wake(&phone).await.map(done),
            Request::Lock { phone } => self.lock(&phone).await.map(done),
            Request::Examine => Ok(Reply::Findings(self.examine().await)),

            Request::Notebooks => self.notebooks().map(Reply::Notebooks),
            Request::WriteNotebook(notebook) => self.write_notebook(&notebook, None).map(done),
            Request::DeleteNotebook { name } => self.delete_notebook(&name).map(done),
            Request::Versions { name } => self.versions(&name).map(Reply::Versions),
            Request::Journal { name, search, limit } => {
                self.journal(&name, &search, limit).await.map(Reply::Journal)
            }

            Request::Settings => Ok(Reply::Settings(Box::new(self.settings_card().await))),
            Request::SaveSettings(settings) => self.save_settings(*settings).map(done),
            Request::Models { service } => self.models_of(&service).await.map(Reply::Models),
            Request::SetKey { service, key } => self.set_key(&service, Some(&key)).await.map(done),
            Request::ForgetKey { service } => self.set_key(&service, None).await.map(done),
            Request::TryModel(choice) => self.try_model(&choice).await,
            Request::InterpretSchedule { when } => self.interpret(&when).await.map(Reply::Reading),

            request => self.ask_about_tasks(request),
        }
    }

    fn ask_about_tasks(self: &Arc<Self>, request: Request) -> Result<Reply, Failure> {
        let done = |()| Reply::Done;
        match request {
            Request::Tasks => {
                let known: Vec<_> = self.state().tasks.values().cloned().collect();
                let cards = known.iter().map(|known| self.task_card(known));
                cards.collect::<Result<_, _>>().map(Reply::Tasks)
            }
            Request::SaveTask(task) => self.save_task(task).map(|card| Reply::Task(Box::new(card))),
            Request::DeleteTask { task } => self.delete_task(&task).map(done),
            Request::ReadSchedule { when } => {
                let now = self.world.clock.zone().to_datetime(self.now());
                let reading = if when.trim().is_empty() {
                    tactotum_protocol::Reading::default()
                } else {
                    self.reading(&schedule::read(&when, now))
                };
                Ok(Reply::Reading(reading))
            }
            Request::ReadWish { text } => Ok(Reply::Wish(self.read_wish(&text))),
            Request::Upcoming { days } => {
                let hours = 24 * i64::from(days.min(DAYS_AHEAD));
                let until = self.now().checked_add(jiff::SignedDuration::from_hours(hours));
                let until = until.map_err(|error| failure(error.to_string(), None))?;
                let zone = self.world.clock.zone();
                Ok(Reply::Upcoming(self.state().agenda.upcoming(until, &zone, MOST_TIMES)))
            }
            Request::Skip { task, how } => self.skip(&task, how).map(done),
            Request::Unskip { task, at } => self.unskip(&task, at).map(done),
            Request::Later { task, minutes } => self.later(&task, minutes).map(|_| Reply::Done),
            Request::ForgetRoute { task } => {
                self.task(&task)?;
                self.store.database.put_route(&task, None).map_err(crate::store::told)?;
                self.tell(News::Tasks);
                Ok(Reply::Done)
            }

            Request::RunNow { task } => {
                let known = self.task(&task)?;
                if let Some(problem) = known.file.problem {
                    return Err(Failure { what: problem, hint: Some("Mend its file first.".to_owned()) });
                }
                let zone = self.world.clock.zone();
                if self.state().agenda.started_by_hand(&task, &zone) {
                    self.agenda_has_changed(std::slice::from_ref(&task))?;
                }
                self.begin(Wish::ByHand(known.file.task)).map(Reply::Started)
            }
            Request::Do { task } => {
                if task.instructions.trim().is_empty() {
                    return Err(failure("there is nothing to do", "Say what you want in plain English."));
                }
                self.begin(Wish::Once(task)).map(Reply::Started)
            }
            Request::Stop { run } => self.stop(&run).map(done),
            Request::Answer { run, yes } => self.answer(&run, yes).map(done),
            Request::Runs { task, limit, before } => {
                self.runs(task.as_ref(), limit, before.as_ref()).map(Reply::Runs)
            }
            Request::Run { run } => self.run_card(&run).map(|card| Reply::Run(Box::new(card))),
            Request::Keep { run, keep } => self.keep(&run, keep).map(done),
            Request::DeleteRun { run } => self.delete_run(&run).map(done),
            Request::StepPicture { run, step } => {
                self.step_picture(&run, step).map(|jpeg| Reply::Picture { jpeg })
            }
            _ => Err(failure("this service does not know that request", "Update it.")),
        }
    }
}
