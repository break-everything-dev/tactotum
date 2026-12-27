//! Phones: which there are, and what is on them.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use base64::Engine as _;
use jiff::Timestamp;
use tactotum_core::gesture::Gesture;
use tactotum_core::guard::Guard;
use tactotum_core::phone::{Phone, PhoneId};
use tactotum_core::ports::PhoneError;
use tactotum_core::screen::{Generation, Screen};
use tactotum_core::task::Allowed;
use tactotum_device::Trouble;
use tactotum_protocol::{AppCard, Failure, NearbyPhone, News, PhoneCard, Reply};

use super::again::{again, names_a_thing};
use super::{Caller, Desk};
use crate::store::{failure, phone_trouble};
use crate::world::Handset;

/// After something was done by hand, wait until nothing has moved for this long, but no longer than that.
const QUIET: Duration = Duration::from_millis(150);
const LONG_ENOUGH: Duration = Duration::from_secs(2);

/// An app that was opened a moment ago is in front before it has drawn anything. It is given so long.
const DRAWN: Duration = Duration::from_secs(15);

/// So many looks at a phone are remembered.
const LOOKS: usize = 4;

/// Something to be done by hand or for a program: see [`Request::Touch`](tactotum_protocol::Request::Touch).
pub struct Touch {
    pub gesture: Gesture,
    pub seen: Option<Generation>,
    pub look: Option<u64>,
    pub allowed: Option<Allowed>,
}

/// What clients were shown lately, so that they can speak of it by numbers.
#[derive(Default)]
pub struct Looks(Mutex<KnownLooks>);

#[derive(Default)]
struct KnownLooks {
    of: HashMap<PhoneId, VecDeque<Screen>>,
    last: u64,
}

impl Looks {
    /// Gives it a number of our own. Those of a phone begin anew now and then, and an old one would mean something new.
    /// Ours go by the clock, so they do not come again after a restart either.
    fn keep(&self, phone: &PhoneId, screen: &mut Screen, now: Timestamp) {
        let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        known.last = (known.last + 1).max(now.as_millisecond().unsigned_abs());
        screen.look = known.last;
        let looks = known.of.entry(phone.clone()).or_default();
        looks.push_back(screen.clone());
        if looks.len() > LOOKS {
            looks.pop_front();
        }
    }

    fn find(&self, phone: &PhoneId, look: u64) -> Option<Screen> {
        let looks = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        looks.of.get(phone)?.iter().find(|screen| screen.look == look).cloned()
    }
}

/// What phones cannot do, as far as they have been talked to.
#[derive(Default)]
pub struct Limits(Mutex<HashMap<PhoneId, Vec<String>>>);

impl Limits {
    fn of(&self, phone: &PhoneId) -> Vec<String> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).get(phone).cloned().unwrap_or_default()
    }

    /// Returns whether this is new.
    fn learn(&self, phone: &PhoneId, limits: Vec<String>) -> bool {
        let is_new = self.of(phone) != limits;
        self.0.lock().unwrap_or_else(PoisonError::into_inner).insert(phone.clone(), limits);
        is_new
    }
}

impl Desk {
    pub async fn phone_cards(&self) -> Vec<PhoneCard> {
        let mut cards = Vec::new();
        for phone in self.world.phones.list() {
            cards.push(self.phone_card(phone).await);
        }
        cards
    }

    async fn phone_card(&self, phone: Phone) -> PhoneCard {
        let mut limits = self.limits.of(&phone.id);
        limits.extend(self.refusal(&phone.id).map(|Failure { what, hint }| {
            format!("{what} {}", hint.unwrap_or_default()).trim_end().to_owned()
        }));
        PhoneCard {
            showing: self.lessons.is_showing(&phone.id),
            limits,
            has_code: self.has_code(&phone.id).await,
            phone,
        }
    }

    /// Tells everybody that something about the phones has changed.
    pub async fn phones_have_changed(&self) {
        let cards = self.phone_cards().await;
        self.tell(News::Phones(cards));
    }

    /// Begins to talk to a phone. That starts a program on it, so it is only done if somebody wants something from
    /// this phone, never just to know more about it.
    pub async fn talk_to(&self, phone: &PhoneId) -> Result<Arc<dyn Handset>, Trouble> {
        let handset = self.world.phones.handset(phone).await?;
        if self.limits.learn(phone, handset.limits()) {
            self.phones_have_changed().await;
        }
        Ok(handset)
    }

    pub async fn handset(&self, phone: &PhoneId) -> Result<Arc<dyn Handset>, Failure> {
        self.talk_to(phone).await.map_err(phone_trouble)
    }

    pub async fn nearby(&self) -> Result<Vec<NearbyPhone>, Failure> {
        let phones = self.world.phones.nearby().await.map_err(phone_trouble)?;
        let card = |phone: tactotum_device::Nearby| NearbyPhone {
            name: phone.name,
            address: phone.address,
            pairing: phone.pairing,
        };
        Ok(phones.into_iter().map(card).collect())
    }

    /// What the guard makes of the apps of a phone.
    pub async fn guard(&self, handset: &dyn Handset) -> Result<Guard, Failure> {
        let apps = handset.apps().await.map_err(lost)?;
        Ok(Guard::new(&apps, &self.state().settings))
    }

    pub async fn apps(&self, phone: &PhoneId) -> Result<Vec<AppCard>, Failure> {
        let handset = self.handset(phone).await?;
        let mut apps = handset.apps().await.map_err(lost)?;
        let guard = Guard::new(&apps, &self.state().settings);
        apps.sort_by_cached_key(|app| app.label.to_lowercase());
        let card = |app: tactotum_core::phone::App| {
            let judged = guard.app(&app.package);
            AppCard {
                out_of_bounds: judged.map(|judged| judged.why.clone()),
                only_suspected: judged.is_some_and(|judged| judged.only_suspected),
                app,
            }
        };
        Ok(apps.into_iter().map(card).collect())
    }

    /// Does something by hand, or for a program. It goes past the guard like everything else.
    pub async fn touch(&self, phone: &PhoneId, touch: Touch, by: &Caller) -> Result<(), Failure> {
        let Touch { gesture, seen, look, allowed } = touch;
        // A program does not get in the way of a task. A person may.
        let queue = self.queue(phone);
        let _turn =
            if allowed.is_some() { Some(queue.try_lock().map_err(|_| in_use_by_a_task())?) } else { None };
        // Whoever does it with their own hand has decided to send or delete something, whoever has written it.
        let program = allowed.is_some().then_some(by);
        let allowed = allowed.unwrap_or(Allowed { send: true, delete: true, apps: Vec::new() });
        let handset = self.handset(phone).await?;
        let guard = self.guard(&*handset).await?;
        // The guard judges what is there now, whatever its author has seen. A look that they name only says what they
        // meant.
        let screen = handset.look().await.map_err(lost)?;
        if seen.is_some_and(|seen| seen != screen.generation) {
            return Err(changed());
        }
        let gesture = match look {
            Some(look) => {
                let old = self.looks.find(phone, look).ok_or_else(changed)?;
                again(&old, &screen, gesture).ok_or_else(changed)?
            }
            // A number without its list means nothing.
            None if names_a_thing(&gesture) => return Err(changed()),
            None => gesture,
        };
        let cleared =
            guard.clear(&screen, gesture, &allowed).map_err(|refusal| failure(refusal.to_string(), None))?;
        let gesture = &cleared.intent().gesture;
        if let Some(program) = program {
            program.may(phone, &guard, &screen, gesture)?;
        }
        handset.act(&cleared).await.map_err(lost)?;
        // Whoever looks next should see what has come of it.
        let _ = handset.settle(QUIET, LONG_ENOUGH).await;
        if let Some(program) = program {
            let now = if program.wants_to_see(phone, gesture) { handset.look().await.ok() } else { None };
            program.has_done(phone, &guard, &screen, gesture, now.as_ref());
        }
        Ok(())
    }

    /// What is on the screen. Where money is, nobody looks closely: see decision 5.
    pub async fn look(&self, phone: &PhoneId, picture: Option<u32>) -> Result<Reply, Failure> {
        let handset = self.handset(phone).await?;
        let guard = self.guard(&*handset).await?;
        let refuse = |screen: &Screen| match guard.about_money(screen) {
            Some(refusal) => Err(failure(refusal.to_string(), None)),
            None => Ok(()),
        };
        let screen = look_at_something(&*handset).await?;
        refuse(&screen)?;
        let picture = match picture {
            Some(longest) => Some(handset.picture(longest.clamp(200, 2000)).await.map_err(lost)?),
            None => None,
        };
        // The list comes last, so that the picture shows nothing that the guard has not seen.
        let mut screen = if picture.is_some() { handset.look().await.map_err(lost)? } else { screen };
        refuse(&screen)?;
        if picture.as_ref().is_some_and(|picture| picture.generation != screen.generation) {
            return Err(changed());
        }
        self.looks.keep(phone, &mut screen, self.now());
        let picture = picture.map(|picture| base64::engine::general_purpose::STANDARD.encode(picture.bytes));
        Ok(Reply::Seen { screen: Box::new(screen), picture })
    }

    pub async fn lock(&self, phone: &PhoneId) -> Result<(), Failure> {
        let queue = self.queue(phone);
        let _turn = queue.try_lock().map_err(|_| in_use_by_a_task())?;
        self.handset(phone).await?.lock().await.map_err(phone_trouble)
    }
}

/// Looks until the window in front holds something. One that never does is shown as it is.
async fn look_at_something(handset: &dyn Handset) -> Result<Screen, Failure> {
    let begun = tokio::time::Instant::now();
    loop {
        let screen = handset.look().await.map_err(lost)?;
        if !screen.blank || begun.elapsed() >= DRAWN {
            return Ok(screen);
        }
        handset.settle(QUIET, LONG_ENOUGH).await.map_err(lost)?;
    }
}

fn changed() -> Failure {
    failure("the screen has changed since it was looked at", "Look again.")
}

pub(super) fn in_use_by_a_task() -> Failure {
    failure("a task is using the phone", "Try again when it is done.")
}

/// For `map_err`.
#[expect(clippy::needless_pass_by_value, reason = "it is handed to map_err")]
fn lost(error: PhoneError) -> Failure {
    failure(error.to_string(), None)
}
