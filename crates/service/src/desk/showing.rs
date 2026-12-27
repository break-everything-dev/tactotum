//! A person shows how something is done, and it becomes a task to look over.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tactotum_core::demonstration::Demonstration;
use tactotum_core::phone::PhoneId;
use tactotum_core::route::Route;
use tactotum_core::task::TaskId;
use tactotum_device::Trouble;
use tactotum_protocol::{Failure, News, Shown};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

use super::Desk;
use crate::store::{failure, phone_trouble};
use crate::words;

/// Drafts that nobody has saved. More than these are forgotten, the oldest first.
const DRAFTS: usize = 8;
/// What a draft is called. No file can have such a name.
const DRAFT: &str = ".draft-";

/// What is being shown, and what was shown.
#[derive(Default)]
pub struct Lessons(Mutex<Inside>);

#[derive(Default)]
struct Inside {
    showing: HashMap<PhoneId, Showing>,
    drafts: Vec<(TaskId, Route)>,
    count: u32,
}

struct Showing {
    /// True: the person has finished. Dropping it: forget it.
    done: oneshot::Sender<bool>,
    result: JoinHandle<Option<Result<Demonstration, Trouble>>>,
}

impl Lessons {
    fn lock(&self) -> MutexGuard<'_, Inside> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn is_showing(&self, phone: &PhoneId) -> bool {
        self.lock().showing.contains_key(phone)
    }

    /// The route that belongs to a draft. It can be had once.
    pub fn take(&self, draft: &TaskId) -> Option<Route> {
        let mut inside = self.lock();
        let place = inside.drafts.iter().position(|(id, _)| id == draft)?;
        Some(inside.drafts.remove(place).1)
    }

    fn keep(&self, route: Route) -> TaskId {
        let mut inside = self.lock();
        inside.count += 1;
        let draft = TaskId(format!("{DRAFT}{}", inside.count));
        inside.drafts.push((draft.clone(), route));
        if inside.drafts.len() > DRAFTS {
            inside.drafts.remove(0);
        }
        draft
    }
}

impl Desk {
    pub async fn start_showing(self: &Arc<Self>, phone: &PhoneId) -> Result<(), Failure> {
        if self.lessons.is_showing(phone) {
            return Err(failure("somebody is showing something on this phone already", None));
        }
        let handset = self.handset(phone).await?;
        let apps = handset.apps().await.unwrap_or_default();
        let mut show = handset.show().await.map_err(phone_trouble)?;
        let (done, mut finished) = oneshot::channel();
        let (desk, on) = (self.clone(), phone.clone());
        let result = tokio::spawn(async move {
            loop {
                tokio::select! {
                    finished = &mut finished => {
                        return if finished == Ok(true) { Some(show.finish().await) } else { None };
                    }
                    moment = show.next() => {
                        let Some(moment) = moment else {
                            // The phone is gone. What was shown so far is still good.
                            return if finished.await == Ok(true) { Some(show.finish().await) } else { None };
                        };
                        desk.tell(News::Saw { phone: on.clone(), what: words::shown(&moment, &apps) });
                    }
                }
            }
        });
        self.lessons.lock().showing.insert(phone.clone(), Showing { done, result });
        self.phones_have_changed().await;
        Ok(())
    }

    pub async fn stop_showing(&self, phone: &PhoneId) -> Result<Shown, Failure> {
        let showing = self.lessons.lock().showing.remove(phone);
        let showing = showing.ok_or_else(|| failure("nobody is showing anything on this phone", None))?;
        let _ = showing.done.send(true);
        let shown = showing.result.await.ok().flatten();
        self.phones_have_changed().await;
        let shown = shown.ok_or_else(|| failure("what was shown is lost", "Show it once more."))?;
        let shown = shown.map_err(phone_trouble)?;
        if shown.moments.is_empty() {
            return Err(failure("nothing was done on the phone", "Do it once while Tactotum watches."));
        }
        let handset = self.handset(phone).await?;
        let apps = handset.apps().await.unwrap_or_default();
        // Without a model the wording is plainer, but it works.
        let models = self.models_for(None).await.unwrap_or_default();
        let lesson = self.world.pilot.learn(&shown, &apps, &models).await;
        Ok(Shown {
            title: lesson.title,
            instructions: lesson.instructions,
            steps: lesson.steps,
            doubts: lesson.doubts,
            draft: self.lessons.keep(lesson.route),
        })
    }

    pub async fn cancel_showing(&self, phone: &PhoneId) -> Result<(), Failure> {
        let showing = self.lessons.lock().showing.remove(phone);
        if showing.is_none() {
            return Err(failure("nobody is showing anything on this phone", None));
        }
        drop(showing);
        self.phones_have_changed().await;
        Ok(())
    }
}
