//! Phones: which there are, what is on them, and unlocking them.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use base64::Engine as _;
use tactotum_core::gesture::Gesture;
use tactotum_core::guard::Guard;
use tactotum_core::phone::{Phone, PhoneId};
use tactotum_core::ports::PhoneError;
use tactotum_core::screen::{Generation, Screen};
use tactotum_core::task::Allowed;
use tactotum_device::{Code, Locked, Trouble};
use tactotum_protocol::{AppCard, Failure, NearbyPhone, News, PhoneCard, Reply, Secret, UnlockCode};

use super::Desk;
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
pub struct Looks(Mutex<HashMap<PhoneId, VecDeque<Screen>>>);

impl Looks {
    fn keep(&self, phone: &PhoneId, screen: &Screen) {
        let mut looks = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let looks = looks.entry(phone.clone()).or_default();
        looks.push_back(screen.clone());
        if looks.len() > LOOKS {
            looks.pop_front();
        }
    }

    fn find(&self, phone: &PhoneId, look: u64) -> Option<Screen> {
        let looks = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        looks.get(phone)?.iter().rev().find(|screen| screen.look == look).cloned()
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

/// What the code of a phone is called in the keyring.
fn code_name(phone: &PhoneId) -> String {
    format!("code/{}", phone.0)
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
        PhoneCard {
            showing: self.lessons.is_showing(&phone.id),
            limits: self.limits.of(&phone.id),
            has_code: self.world.keyring.has(&code_name(&phone.id)).await,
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
    pub async fn touch(&self, phone: &PhoneId, touch: Touch) -> Result<(), Failure> {
        let Touch { gesture, seen, look, allowed } = touch;
        // A program does not get in the way of a task. A person may.
        let queue = self.queue(phone);
        let _turn =
            if allowed.is_some() { Some(queue.try_lock().map_err(|_| in_use_by_a_task())?) } else { None };
        // Whoever does it with their own hand has decided to send or delete something.
        let allowed = allowed.unwrap_or(Allowed { send: true, delete: true, apps: Vec::new() });
        let handset = self.handset(phone).await?;
        // Numbers of nodes belong to one look. The phone finds the thing that had the number then, wherever it is now.
        let screen = match look {
            Some(look) => self.looks.find(phone, look).ok_or_else(changed)?,
            None => handset.look().await.map_err(lost)?,
        };
        if seen.is_some_and(|seen| seen != screen.generation) {
            return Err(changed());
        }
        let guard = self.guard(&*handset).await?;
        let cleared =
            guard.clear(&screen, gesture, &allowed).map_err(|refusal| failure(refusal.to_string(), None))?;
        handset.act(&cleared).await.map_err(lost)?;
        // Whoever looks next should see what has come of it.
        let _ = handset.settle(QUIET, LONG_ENOUGH).await;
        Ok(())
    }

    /// What is on the screen. Where money is, nobody looks closely: see decision 5.
    pub async fn look(&self, phone: &PhoneId, picture: Option<u32>) -> Result<Reply, Failure> {
        let handset = self.handset(phone).await?;
        let guard = self.guard(&*handset).await?;
        let screen = look_at_something(&*handset).await?;
        let picture = match picture {
            Some(longest) => Some(handset.picture(longest.clamp(200, 2000)).await.map_err(lost)?),
            None => None,
        };
        // The list comes last, so that the picture shows nothing that the guard has not seen.
        let screen = if picture.is_some() { handset.look().await.map_err(lost)? } else { screen };
        for package in screen.windows.iter().chain([&screen.package]) {
            if let Some(app) = guard.app(package) {
                return Err(failure(format!("{} is out of bounds: {}", app.label, app.why), None));
            }
        }
        if picture.as_ref().is_some_and(|picture| picture.generation != screen.generation) {
            return Err(changed());
        }
        self.looks.keep(phone, &screen);
        let picture = picture.map(|picture| base64::engine::general_purpose::STANDARD.encode(picture.bytes));
        Ok(Reply::Seen { screen: Box::new(screen), picture })
    }

    /// Wakes and unlocks a phone for whoever wants to do something by hand.
    pub async fn wake(&self, phone: &PhoneId) -> Result<(), Failure> {
        let handset = self.handset(phone).await?;
        let code = self.code(phone).await.unwrap_or_default();
        handset.unlock(code.as_ref()).await.map_err(|locked| still_locked(&locked))
    }

    pub async fn lock(&self, phone: &PhoneId) -> Result<(), Failure> {
        let queue = self.queue(phone);
        let _turn = queue.try_lock().map_err(|_| in_use_by_a_task())?;
        self.handset(phone).await?.lock().await.map_err(phone_trouble)
    }

    pub async fn set_code(&self, phone: &PhoneId, code: &UnlockCode) -> Result<(), Failure> {
        if !self.world.keyring.is_there().await {
            return Err(failure(
                "there is no keyring on this computer, so the code cannot be kept safely",
                "Install and open KWallet or GNOME Keyring, or let the phone stay unlocked at home (Extend Unlock).",
            ));
        }
        // What cannot be a code is refused before it is kept, and never costs an attempt.
        open_code(code)?;
        let (kind, secret) = match code {
            UnlockCode::Pin(secret) => ("pin", secret),
            UnlockCode::Password(secret) => ("password", secret),
            UnlockCode::Pattern(secret) => ("pattern", secret),
        };
        let kept = Secret(format!("{kind}:{}", secret.0));
        self.world.keyring.put(&code_name(phone), "Tactotum: the code of a phone", &kept).await?;
        self.phones_have_changed().await;
        Ok(())
    }

    pub async fn forget_code(&self, phone: &PhoneId) -> Result<(), Failure> {
        self.world.keyring.forget(&code_name(phone)).await?;
        self.phones_have_changed().await;
        Ok(())
    }

    /// The code of a phone, for the way from the keyring to the phone. Fails if the keyring is locked.
    pub async fn code(&self, phone: &PhoneId) -> Result<Option<Code>, Failure> {
        let Some(kept) = self.world.keyring.get(&code_name(phone)).await? else { return Ok(None) };
        Ok(kept.0.split_once(':').and_then(|(kind, secret)| match kind {
            "pin" => Code::pin(secret).ok(),
            "password" => Code::password(secret).ok(),
            "pattern" => Code::pattern(secret).ok(),
            _ => None,
        }))
    }

    /// Locks the phone and unlocks it again, to see whether it works.
    pub async fn try_unlock(&self, phone: &PhoneId) -> Result<(), Failure> {
        let queue = self.queue(phone);
        let _turn = queue.try_lock().map_err(|_| in_use_by_a_task())?;
        let handset = self.handset(phone).await?;
        let code = self.code(phone).await?;
        handset.lock().await.map_err(phone_trouble)?;
        handset.unlock(code.as_ref()).await.map_err(|locked| still_locked(&locked))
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

fn in_use_by_a_task() -> Failure {
    failure("a task is using the phone", "Try again when it is done.")
}

/// For `map_err`.
#[expect(clippy::needless_pass_by_value, reason = "it is handed to map_err")]
fn lost(error: PhoneError) -> Failure {
    failure(error.to_string(), None)
}

fn open_code(code: &UnlockCode) -> Result<Code, Failure> {
    let code = match code {
        UnlockCode::Pin(secret) => Code::pin(secret.0.as_str()),
        UnlockCode::Password(secret) => Code::password(secret.0.as_str()),
        UnlockCode::Pattern(secret) => Code::pattern(secret.0.as_str()),
    };
    code.map_err(|bad| failure(bad.to_string(), None))
}

/// Why a phone is still locked, and what to do.
pub fn still_locked(locked: &Locked) -> Failure {
    let hint = match locked {
        Locked::WrongCode => Some(
            "Tell Tactotum the right one. It is tried only once, so that the phone does not lock you out.",
        ),
        Locked::NoCode { .. } => {
            Some("Unlock the phone, let it stay unlocked at home (Extend Unlock), or give Tactotum the code.")
        }
        Locked::OtherKind { .. } => Some("Tell Tactotum the code that the phone uses now."),
        Locked::WaitFirst => Some("Unlock it yourself once."),
        Locked::Unclear => Some("Unlock it yourself once, and see whether Tactotum knows the right code."),
        Locked::NotEncrypted => Some("Use a cable, or pair the phone by Wi-Fi with a code."),
        Locked::NotReached => {
            Some("Unlock it yourself, and tell us which phone it is if this happens again.")
        }
        Locked::Trouble(trouble) => trouble.hint(),
    };
    failure(locked.to_string(), hint)
}
