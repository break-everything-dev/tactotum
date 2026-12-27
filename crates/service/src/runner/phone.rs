//! Getting hold of the phone, and giving it back.

use std::sync::Arc;
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use tactotum_core::gesture::{Gesture, Key};
use tactotum_core::guard::Guard;
use tactotum_core::phone::{Phone, PhoneId, Presence, Reach};
use tactotum_core::run::Outcome;
use tactotum_core::task::{Allowed, WhenInUse};
use tactotum_device::{Locked, Work};
use tactotum_protocol::{Failure, News};
use tokio::time::Instant;

use super::{Result, Runner, Wish, failed};
use crate::desk::still_locked;
use crate::notices;
use crate::store::{failure, phone_trouble};
use crate::world::{Camera, Film, Handset, Hold};

/// How long to give a phone that does not say when it was touched last before asking it again.
const ASK_AGAIN: Duration = Duration::from_secs(15);
/// Putting the phone back must not take for ever if it is gone.
const PUTTING_BACK: Duration = Duration::from_secs(15);
/// Going to the home screen is over when nothing has moved for this long, but at the latest after that.
const QUIET: Duration = Duration::from_millis(150);
const GONE_HOME: Duration = Duration::from_secs(3);

type Checked<T> = std::result::Result<T, Outcome>;

impl Runner {
    /// Waits for something, but not after the run was stopped.
    pub async fn unless_stopped<T>(&self, what: impl Future<Output = T>) -> Checked<T> {
        tokio::select! {
            biased;
            why = self.stop.wanted() => Err(Outcome::Stopped(why)),
            done = what => Ok(done),
        }
    }

    /// Until when it makes sense to wait for the phone.
    fn deadline(&self) -> Timestamp {
        let minutes = i64::from(self.desk.state().settings.late_minutes);
        let planned =
            if let Wish::Due { due, .. } = &self.wish { due.at.min(self.began) } else { self.began };
        planned.checked_add(SignedDuration::from_mins(minutes)).unwrap_or(planned)
    }

    /// Waits for something until the deadline, or gives up with this outcome.
    async fn in_time<T>(
        &self,
        what: impl Future<Output = T>,
        else_say: impl FnOnce() -> Outcome,
    ) -> Checked<T> {
        let left = self.deadline().duration_since(self.desk.now());
        let left = Duration::try_from(left).unwrap_or_default();
        let done = self.unless_stopped(tokio::time::timeout(left, what)).await?;
        done.map_err(|_| else_say())
    }

    /// The phone of the task, or the only one. A task that was due waits for it to come back.
    pub async fn find_phone(&self) -> Checked<PhoneId> {
        let wanted = self.wish.task().phone.clone();
        let mut phones = self.desk.world.phones.watch();
        let choose = |phones: &[Phone]| choose(phones, wanted.as_ref());
        let missing = match choose(&phones.borrow_and_update()) {
            Ok(phone) => return Ok(phone),
            Err(missing) => missing,
        };
        if !self.wish.is_due() || !missing.may_come_back {
            return Err(failed(&missing.why));
        }
        self.busy("Waiting for the phone");
        let comes_back = async {
            while phones.changed().await.is_ok() {
                if let Ok(phone) = choose(&phones.borrow_and_update()) {
                    return phone;
                }
            }
            std::future::pending().await
        };
        self.in_time(comes_back, || Outcome::Skipped(missing.why.what.clone())).await
    }

    pub async fn connect(&self, phone: &PhoneId) -> Checked<Arc<dyn Handset>> {
        self.busy("Connecting to the phone");
        let handset = self.unless_stopped(self.desk.talk_to(phone)).await?;
        handset.map_err(|trouble| failed(&phone_trouble(trouble)))
    }

    /// Waits until nobody is using the phone, or does what the task says about that. Returns how the phone was found.
    pub async fn wait_until_free(&self, handset: &dyn Handset) -> Checked<Presence> {
        let limit = u64::from(self.desk.state().settings.in_use_seconds);
        let lost = |error: tactotum_core::ports::PhoneError| failed(&failure(error.to_string(), None));
        let presence = handset.presence().await.map_err(lost)?;
        if !self.wish.is_due() {
            // Whoever starts it now knows what they are doing, but may not have heard the phone ring.
            return if presence.in_call {
                Err(Outcome::Failed("Somebody is on the phone.".to_owned()))
            } else {
                Ok(presence)
            };
        }
        let policy = self.wish.task().in_use;
        if policy == WhenInUse::Run && !presence.in_call {
            return Ok(presence);
        }
        let Some(first_wait) = busy_for(&presence, limit) else { return Ok(presence) };
        if policy == WhenInUse::Skip {
            return Err(Outcome::Skipped("Somebody was using the phone.".to_owned()));
        }
        self.busy("Waiting until nobody is using the phone");
        let mut news = handset.news();
        let free = async {
            let mut wait = first_wait;
            loop {
                tokio::select! {
                    () = tokio::time::sleep(wait) => {}
                    // It was locked, perhaps. A finger only makes the wait longer.
                    _ = news.recv() => tokio::time::sleep(Duration::from_secs(1)).await,
                }
                match handset.presence().await {
                    Ok(presence) => match busy_for(&presence, limit) {
                        None => return Ok(presence),
                        Some(longer) => wait = longer,
                    },
                    Err(error) => return Err(lost(error)),
                }
            }
        };
        self.in_time(free, || Outcome::Skipped("Somebody was using the phone all the time.".to_owned()))
            .await?
    }

    /// Wakes the phone and gets past the lock screen.
    ///
    /// Meanwhile a camera gets ready, so that nobody has to wait for it. What is to be seen here is not filmed.
    pub async fn open(&self, phone: &PhoneId, handset: &dyn Handset) -> Checked<Option<Box<dyn Camera>>> {
        let camera = self.camera(handset);
        self.busy("Unlocking the phone");
        // A locked keyring is no reason to give up yet: the phone may be open.
        let (code, keyring) = match self.desk.code(phone).await {
            Ok(code) => (code, None),
            Err(failure) => (None, Some(failure)),
        };
        let locked = match self.unless_stopped(handset.unlock(code.as_ref())).await? {
            Ok(()) => return Ok(camera),
            Err(locked) => locked,
        };
        drop(code);
        let why = keyring
            .filter(|_| matches!(locked, Locked::NoCode { .. }))
            .unwrap_or_else(|| still_locked(&locked));
        let needs_you = || {
            let hint = why.hint.as_deref().unwrap_or_default();
            Outcome::NeedsYou(format!("{} {hint}", why.what).trim_end().to_owned())
        };
        if !matches!(locked, Locked::NoCode { .. }) {
            return Err(needs_you());
        }
        // That may take hours.
        drop(camera);
        // The third way of decision 6: its owner unlocks it, and the task waits.
        self.busy("Waiting for you to unlock the phone");
        let _notice = notices::please_unlock(&self.desk, &self.wish.task().title).await;
        let mut news = handset.news();
        let unlocked = async {
            loop {
                if handset.presence().await.is_ok_and(|presence| presence.awake && !presence.locked) {
                    return;
                }
                let _ = tokio::time::timeout(ASK_AGAIN, news.recv()).await;
            }
        };
        self.in_time(unlocked, needs_you).await?;
        Ok(self.camera(handset))
    }

    /// Goes to the home screen if the owner has left something open that is out of bounds. It has nothing to do with
    /// the task, so it neither ends the run nor gets into the film.
    pub async fn leave_what_is_out_of_bounds(&self, handset: &dyn Handset, guard: &Guard) -> Checked<()> {
        let leave = async {
            let screen = handset.look().await.map_err(|error| error.to_string())?;
            if guard.about_money(&screen).is_some() {
                self.go_home(handset).await?;
                handset.settle(QUIET, GONE_HOME).await.map_err(|error| error.to_string())?;
            }
            Ok::<_, String>(())
        };
        if let Err(why) = self.unless_stopped(leave).await? {
            // The pilot looks again, and ends the run if it has to.
            tracing::debug!(why, "the phone stays where it is");
        }
        Ok(())
    }

    /// Begins to use the phone.
    pub async fn hold(&self, handset: &dyn Handset, guard: &Guard) -> Checked<Box<dyn Hold>> {
        let work = Work {
            out_of_bounds: guard.packages().map(str::to_owned).collect(),
            dark: self.desk.state().settings.keep_dark,
            despite_fingers: false,
        };
        let hold = self.unless_stopped(handset.begin(work)).await?;
        hold.map_err(|trouble| failed(&phone_trouble(trouble)))
    }

    /// A camera, if the task wants a film and there is room for it.
    fn camera(&self, handset: &dyn Handset) -> Option<Box<dyn Camera>> {
        if !self.wish.task().film {
            return None;
        }
        if !self.desk.has_room() {
            let what = "There is hardly any room left on the disk, so nothing is filmed.".to_owned();
            self.desk.tell(News::Problem(Failure { what, hint: Some("Make some room.".to_owned()) }));
            return None;
        }
        handset.camera()
    }

    /// Begins to film. Nobody waits for the first picture.
    pub fn film(&self, camera: Box<dyn Camera>) -> Option<Box<dyn Film>> {
        let folder = self.desk.store.films.of(&self.id).ok()?;
        folder.prepare().ok()?;
        let sound = self.desk.state().settings.film_sound;
        Some(camera.film(&folder.film(), sound))
    }

    /// Ends the film. Steps are found in it by the time since its first picture, which came some time after the run
    /// had begun, or before.
    pub async fn end_film(&self, film: Box<dyn Film>, pilot_began: Instant) {
        let (film_at, run_at) = (film.position(), pilot_began.elapsed());
        if let Err(trouble) = film.finish().await {
            tracing::warn!(%trouble, "there is no film of this run");
            return;
        }
        let in_film =
            |millis: u64| (millis + film_at.as_millis() as u64).saturating_sub(run_at.as_millis() as u64);
        self.note(|running| {
            running.run.film = true;
            for step in &mut running.steps {
                step.at_millis = in_film(step.at_millis);
            }
        });
        let steps = self.desk.state().running.get(&self.id).map(|running| running.steps.clone());
        for step in steps.unwrap_or_default() {
            if let Err(error) = self.desk.store.database.put_step(&self.id, &step) {
                tracing::warn!(%error, "a step is not where it should be in the film");
            }
        }
    }

    /// Leaves the phone as it was found: locked if it was locked, and otherwise on its home screen.
    pub async fn put_back(&self, handset: &dyn Handset, before: Presence, result: &Checked<Result>) {
        let taken_over =
            matches!(result, Ok(Result { outcome: Outcome::Stopped(_), .. }) | Err(Outcome::Stopped(_)))
                && self.stop.reason().is_some_and(|why| why.contains("touched"));
        if taken_over {
            // It is in the hands of its owner.
            return;
        }
        let was_closed = before.locked || !before.awake;
        let lock = was_closed && self.desk.state().settings.lock_after;
        let back = async {
            if lock {
                self.busy("Locking the phone");
            }
            if let Err(why) = self.go_home(handset).await {
                tracing::debug!(why, "the phone stays where it is");
            }
            if lock && let Err(trouble) = handset.lock().await {
                let what = format!("The phone could not be locked again: {trouble}.");
                tracing::warn!(what);
                self.desk
                    .tell(News::Problem(Failure { what, hint: Some("Please lock it yourself.".to_owned()) }));
            }
        };
        if tokio::time::timeout(PUTTING_BACK, back).await.is_err() {
            tracing::warn!("the phone did not answer while it was put back");
            if lock {
                let what = "The phone did not answer when it should have been locked.".to_owned();
                self.desk.tell(News::Problem(Failure { what, hint: Some("See whether it is.".to_owned()) }));
            }
        }
    }

    /// The guard has the last word here too. If it refuses, the phone is only locked.
    async fn go_home(&self, handset: &dyn Handset) -> std::result::Result<(), String> {
        let screen = handset.look().await.map_err(|error| error.to_string())?;
        let guard = self.desk.guard(handset).await.map_err(|failure| failure.to_string())?;
        let home = Gesture::Press(Key::Home);
        let cleared =
            guard.clear(&screen, home, &Allowed::default()).map_err(|refusal| refusal.to_string())?;
        handset.act(&cleared).await.map_err(|error| error.to_string())
    }
}

/// How long to wait before asking again, or `None` if nobody is using the phone.
fn busy_for(presence: &Presence, limit: u64) -> Option<Duration> {
    if presence.in_call {
        return Some(ASK_AGAIN);
    }
    if !presence.awake || presence.locked {
        return None;
    }
    match presence.idle_seconds {
        Some(idle) if idle >= limit => None,
        Some(idle) => Some(Duration::from_secs(limit - idle)),
        None => Some(ASK_AGAIN),
    }
}

/// Why there is no phone for a task.
struct Missing {
    why: Failure,
    may_come_back: bool,
}

fn choose(phones: &[Phone], wanted: Option<&PhoneId>) -> std::result::Result<PhoneId, Missing> {
    let missing =
        |what: &str, hint: &'static str, may_come_back| Missing { why: failure(what, hint), may_come_back };
    let ready: Vec<&Phone> = phones.iter().filter(|phone| phone.reach == Reach::Ready).collect();
    match (wanted, ready.as_slice()) {
        (Some(wanted), ready) if ready.iter().any(|phone| phone.id == *wanted) => Ok(wanted.clone()),
        (None, [only]) => Ok(only.id.clone()),
        (None, [_, _, ..]) => Err(missing(
            "there are several phones, and the task does not say which",
            "Choose one for this task.",
            false,
        )),
        (wanted, _) => {
            let known = phones.iter().find(|phone| wanted.is_none_or(|wanted| phone.id == *wanted));
            let trouble = match known.map(|phone| phone.reach) {
                Some(Reach::NotAllowedYet) => tactotum_device::Trouble::NotAllowedYet,
                Some(Reach::NoPermission) => tactotum_device::Trouble::NoPermission,
                _ => tactotum_device::Trouble::NotConnected,
            };
            Err(Missing { why: phone_trouble(trouble), may_come_back: true })
        }
    }
}
