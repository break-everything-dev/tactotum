//! Unlocking phones, and the codes for it.
//!
//! A phone that gets wrong codes locks itself for longer and longer, or erases itself. So there is one way only by which
//! a code reaches a phone, [`Desk::unlock`], and whatever was sent there without an answer that it was right is not sent
//! again. See decision 6.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use tactotum_core::phone::PhoneId;
use tactotum_device::{Code, Locked};
use tactotum_protocol::{Failure, Secret, UnlockCode};

use super::Desk;
use super::phones::in_use_by_a_task;
use crate::notices;
use crate::store::{failure, phone_trouble, told};
use crate::world::Handset;

/// Only one at a time tries to unlock a phone. Two would send a wrong code twice.
#[derive(Default)]
pub struct Unlocking(Mutex<HashMap<PhoneId, Arc<tokio::sync::Mutex<()>>>>);

/// The phone is still locked.
pub struct StillLocked {
    /// Why, and what to do.
    pub why: Failure,
    /// It wants a code, and we have none to send. Its owner can unlock it.
    pub wants_its_owner: bool,
    /// It has just got a code from us, and has not said that it was right.
    pub refused_now: bool,
}

impl StillLocked {
    const fn because(why: Failure) -> Self {
        Self { why, wants_its_owner: false, refused_now: false }
    }
}

/// What the code of a phone is called in the keyring.
fn code_name(phone: &PhoneId) -> String {
    format!("code/{}", phone.0)
}

impl Desk {
    pub async fn has_code(&self, phone: &PhoneId) -> bool {
        self.world.keyring.has(&code_name(phone)).await
    }

    /// Wakes a phone and gets past its lock screen, with its code if there is one that may be sent.
    ///
    /// Must be waited for to the end. If it is dropped in the middle, the code counts as refused.
    pub async fn unlock(&self, phone: &PhoneId, handset: &dyn Handset) -> Result<(), StillLocked> {
        let turn = {
            let mut turns = self.unlocking.0.lock().unwrap_or_else(PoisonError::into_inner);
            turns.entry(phone.clone()).or_default().clone()
        };
        let _turn = turn.lock().await;
        // This also shows whether the phone can be reached at all, before anything is sent to it.
        let presence = handset.presence().await;
        let presence = presence.map_err(|error| StillLocked::because(failure(error.to_string(), None)))?;
        if presence.awake && !presence.locked {
            self.was_unlocked_by_hand(phone).await;
            if handset.unlock(None).await.is_ok() {
                return Ok(());
            }
        }
        let (code, no_code) = match self.refusal(phone) {
            Some(refusal) => (None, Some(refusal)),
            None => match self.code(phone).await {
                Ok(code) => (code, None),
                // A locked keyring is no reason to give up yet: the phone may want no code.
                Err(failure) => (None, Some(failure)),
            },
        };
        let Some(code) = code else {
            return handset.unlock(None).await.map_err(|locked| {
                let wants_its_owner = matches!(locked, Locked::NoCode { .. });
                let why = no_code.filter(|_| wants_its_owner).unwrap_or_else(|| still_locked(&locked));
                StillLocked { why, wants_its_owner, refused_now: false }
            });
        };
        // Before it is sent, not after. If this cannot be written down, nothing is sent.
        let database = &self.store.database;
        database.code_is_tried(phone).map_err(|error| StillLocked::because(told(error)))?;
        let result = handset.unlock(Some(&code)).await;
        drop(code);
        let refused_now = match &result {
            // Nothing was tried in all of the latter.
            Ok(())
            | Err(
                Locked::NoCode { .. }
                | Locked::OtherKind { .. }
                | Locked::WaitFirst
                | Locked::NotEncrypted
                | Locked::NotReached,
            ) => {
                if let Err(error) = database.code_was_not_refused(phone) {
                    tracing::warn!(%error, "the code of a phone counts as refused, and was not");
                }
                false
            }
            Err(Locked::WrongCode | Locked::Unclear | Locked::Trouble(_)) => true,
        };
        if refused_now {
            self.phones_have_changed().await;
        }
        result.map_err(|locked| StillLocked {
            why: still_locked(&locked),
            wants_its_owner: matches!(locked, Locked::NoCode { .. }),
            refused_now,
        })
    }

    /// Why the code of a phone is not sent any more, if it is not.
    pub fn refusal(&self, phone: &PhoneId) -> Option<Failure> {
        let refused = match self.store.database.refused_code(phone) {
            Ok(refused) => refused?,
            // Who does not know should not try.
            Err(error) => return Some(told(error)),
        };
        let what = "The phone did not accept the code that Tactotum knows, or did not say whether it did. So it is not \
                    sent again, or the phone might lock you out.";
        let hint = if refused.for_good {
            "Set it anew: “tactotum unlock-code set”."
        } else {
            "Set it anew: “tactotum unlock-code set”. If you unlock the phone yourself, it is tried once more."
        };
        Some(Failure { what: what.to_owned(), hint: Some(hint.to_owned()) })
    }

    /// The phone is open, and not because of us.
    pub async fn was_unlocked_by_hand(&self, phone: &PhoneId) {
        match self.store.database.give_code_a_second_chance(phone) {
            Ok(true) => self.phones_have_changed().await,
            Ok(false) => {}
            Err(error) => tracing::warn!(%error, "a code gets no second chance"),
        }
    }

    /// Wakes and unlocks a phone for whoever wants to do something by hand, or for a program.
    pub async fn wake(self: &Arc<Self>, phone: &PhoneId) -> Result<(), Failure> {
        let handset = self.handset(phone).await?;
        self.unlock(phone, &*handset).await.map_err(|locked| {
            if locked.refused_now {
                // A program may have asked for it, and its owner has to know.
                notices::code_was_refused(self, &locked.why);
            }
            locked.why
        })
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
        self.store.database.code_is_new(phone).map_err(told)?;
        self.phones_have_changed().await;
        Ok(())
    }

    pub async fn forget_code(&self, phone: &PhoneId) -> Result<(), Failure> {
        self.world.keyring.forget(&code_name(phone)).await?;
        self.store.database.code_is_new(phone).map_err(told)?;
        self.phones_have_changed().await;
        Ok(())
    }

    /// The code of a phone, for the way from the keyring to the phone. Fails if the keyring is locked.
    async fn code(&self, phone: &PhoneId) -> Result<Option<Code>, Failure> {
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
        // Nobody is locked out only to be told that it cannot be tried.
        if let Some(refusal) = self.refusal(phone) {
            return Err(refusal);
        }
        self.code(phone).await?;
        handset.lock().await.map_err(phone_trouble)?;
        self.unlock(phone, &*handset).await.map_err(|locked| locked.why)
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
fn still_locked(locked: &Locked) -> Failure {
    let hint = match locked {
        Locked::WrongCode => Some(
            "Tell Tactotum the right one. This one is not sent again, so that the phone does not lock you out.",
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
