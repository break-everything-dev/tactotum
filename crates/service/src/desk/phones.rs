//! Phones: which there are, what is on them, and unlocking them.

use std::sync::Arc;

use tactotum_core::gesture::{Gesture, Intent};
use tactotum_core::guard::Guard;
use tactotum_core::phone::{Phone, PhoneId, Reach};
use tactotum_core::screen::Generation;
use tactotum_core::task::Allowed;
use tactotum_device::{Code, Locked};
use tactotum_protocol::{AppCard, Failure, NearbyPhone, News, PhoneCard, Secret, UnlockCode};
use zeroize::Zeroizing;

use super::Desk;
use crate::store::{failure, phone_trouble};
use crate::world::Handset;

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
        let has_code = matches!(self.world.keyring.get(&code_name(&phone.id)).await, Ok(Some(_)));
        // A phone that nobody uses is not woken up just to ask what it cannot do.
        let limits = match phone.reach {
            Reach::Ready => self.world.phones.handset(&phone.id).await.map(|handset| handset.limits()),
            _ => Ok(Vec::new()),
        };
        PhoneCard {
            showing: self.lessons.is_showing(&phone.id),
            limits: limits.unwrap_or_default(),
            has_code,
            phone,
        }
    }

    /// Tells everybody that something about the phones has changed.
    pub async fn phones_have_changed(&self) {
        let cards = self.phone_cards().await;
        self.tell(News::Phones(cards));
    }

    pub async fn handset(&self, phone: &PhoneId) -> Result<Arc<dyn Handset>, Failure> {
        self.world.phones.handset(phone).await.map_err(phone_trouble)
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
        let apps = handset.apps().await.map_err(|error| failure(error.to_string(), None))?;
        Ok(Guard::new(&apps, &self.state().settings))
    }

    pub async fn apps(&self, phone: &PhoneId) -> Result<Vec<AppCard>, Failure> {
        let handset = self.handset(phone).await?;
        let mut apps = handset.apps().await.map_err(|error| failure(error.to_string(), None))?;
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

    /// Does something by hand. It goes past the guard like everything else.
    pub async fn touch(
        &self,
        phone: &PhoneId,
        gesture: Gesture,
        seen: Option<Generation>,
    ) -> Result<(), Failure> {
        let handset = self.handset(phone).await?;
        let wrong = |error: tactotum_core::ports::PhoneError| failure(error.to_string(), None);
        let screen = handset.look().await.map_err(wrong)?;
        if seen.is_some_and(|seen| seen != screen.generation) {
            return Err(failure("the screen has changed since it was looked at", "Look again."));
        }
        let guard = self.guard(&*handset).await?;
        // Whoever does it by hand has decided to send or delete it.
        let allowed = Allowed { send: true, delete: true, apps: Vec::new() };
        let cleared =
            guard.clear(&screen, gesture, &allowed).map_err(|refusal| failure(refusal.to_string(), None))?;
        let Intent { .. } = cleared.intent();
        handset.act(&cleared).await.map_err(wrong)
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

    /// The code of a phone, for the way from the keyring to the phone.
    pub async fn code(&self, phone: &PhoneId) -> Option<Code> {
        let kept = self.world.keyring.get(&code_name(phone)).await.ok()??;
        let kept = Zeroizing::new(kept.0);
        let (kind, secret) = kept.split_once(':')?;
        match kind {
            "pin" => Code::pin(secret).ok(),
            "password" => Code::password(secret).ok(),
            "pattern" => Code::pattern(secret).ok(),
            _ => None,
        }
    }

    /// Locks the phone and unlocks it again, to see whether it works.
    pub async fn try_unlock(&self, phone: &PhoneId) -> Result<(), Failure> {
        let queue = self.queue(phone);
        let Ok(_turn) = queue.try_lock() else {
            return Err(failure("a task is using the phone", "Try again when it is done."));
        };
        let handset = self.handset(phone).await?;
        let code = self.code(phone).await;
        handset.lock().await.map_err(phone_trouble)?;
        handset.unlock(code.as_ref()).await.map_err(|locked| still_locked(&locked))
    }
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
        Locked::NotEncrypted => Some("Use a cable, or pair the phone by Wi-Fi with a code."),
        Locked::NotReached => {
            Some("Unlock it yourself, and tell us which phone it is if this happens again.")
        }
        Locked::Trouble(trouble) => trouble.hint(),
    };
    failure(locked.to_string(), hint)
}
