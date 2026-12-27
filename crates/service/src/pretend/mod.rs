//! A made-up phone, a made-up model and a made-up owner, to develop and to show Tactotum without a phone.
//!
//! The phone is that of `testkit`, and everything between it and the clients is real: the clock, the queue, the
//! pilot, the guard, the store and the door.

mod mind;
mod ollama;
mod phone;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use tactotum_core::ports::{Model, ModelError};
use tactotum_core::settings::ModelService;
use tactotum_core::task::{Allowed, Memory, Task, TaskId, WhenInUse};
use tactotum_models::Tried;
use tactotum_protocol::{Failure, ModelCard, Secret};
use tactotum_store::TaskFolder;

use crate::clock::SystemClock;
use crate::real::{NoDesktop, RealPilot};
use crate::store::told;
use crate::world::{Keyring, Minds, World};

use mind::PretendModel;

pub use ollama::serve_model;
pub use phone::PretendPhones;
#[cfg(test)]
pub use phone::Verdict;

/// The model of whoever has not chosen one.
const USUAL: &str = "made-up-vl:8b";

/// A made-up world.
pub fn world() -> World {
    world_with(Arc::new(PretendPhones::new()))
}

/// The same with a phone that somebody holds on to.
pub fn world_with(phones: Arc<PretendPhones>) -> World {
    World {
        phones,
        minds: Arc::new(PretendMinds),
        pilot: Arc::new(RealPilot),
        desktop: Arc::new(NoDesktop),
        keyring: Arc::new(PretendKeyring::default()),
        clock: Arc::new(SystemClock),
    }
}

/// Puts a few tasks into an empty folder, so that there is something to see.
pub fn furnish(tasks: &TaskFolder) -> Result<(), Failure> {
    if !tasks.list().map_err(told)?.is_empty() {
        return Ok(());
    }
    let task = |title: &str, when: &str, instructions: &str| Task {
        id: TaskId::default(),
        title: title.to_owned(),
        instructions: instructions.to_owned(),
        when: when.to_owned(),
        enabled: true,
        phone: None,
        memory: Memory::Off,
        allowed: Allowed::default(),
        in_use: WhenInUse::Wait,
        minutes: 5,
        film: true,
        models: None,
    };
    let lights = "Open Lumen and switch on the ceiling lamp in the living room.";
    let gems = "Open Gem Garden and collect the daily reward.";
    let message = "Open Chatter and send Robin a good morning.";
    let bank = "Open Example Bank and look at the balance.";
    for task in [
        task("Evening lights", "every day at 19:30", lights),
        Task { memory: Memory::Own, ..task("Daily reward", "every day at 9:00", gems) },
        task("Good morning, Robin", "weekdays at 7:45", message),
        Task { enabled: false, ..task("Out of bounds", "every Friday at 18:00", bank) },
    ] {
        tasks.save(&task).map_err(told)?;
    }
    Ok(())
}

/// Models that know a handful of tasks.
#[derive(Debug, Clone, Copy)]
struct PretendMinds;

#[async_trait]
impl Minds for PretendMinds {
    fn model(
        &self,
        _: &ModelService,
        model: &str,
        _: Option<&Secret>,
        _: bool,
    ) -> Result<Arc<dyn Model>, Failure> {
        Ok(Arc::new(PretendModel(if model.is_empty() { USUAL } else { model }.to_owned())))
    }

    fn are_needed(&self) -> bool {
        false
    }

    async fn try_out(&self, model: &dyn Model) -> Result<Tried, ModelError> {
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        Ok(Tried { millis: 420, sees: model.abilities().sees })
    }

    async fn list(&self, _: &ModelService, _: Option<&Secret>, _: bool) -> Result<Vec<ModelCard>, Failure> {
        let model = |name: &str, sees, gigabytes: u64, note: Option<&str>| ModelCard {
            model: name.to_owned(),
            sees: Some(sees),
            bytes: Some(gigabytes * 1_000_000_000),
            note: note.map(str::to_owned),
        };
        Ok(vec![
            model("made-up:4b", false, 3, None),
            model(USUAL, true, 6, Some("Quick, and good enough for most tasks.")),
        ])
    }
}

/// A keyring that forgets everything when the service ends.
#[derive(Default)]
pub struct PretendKeyring(Mutex<HashMap<String, Secret>>);

#[async_trait]
impl Keyring for PretendKeyring {
    async fn is_there(&self) -> bool {
        true
    }

    async fn has(&self, name: &str) -> bool {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).contains_key(name)
    }

    async fn get(&self, name: &str) -> Result<Option<Secret>, Failure> {
        // A real one is asked over the bus.
        tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        Ok(self.0.lock().unwrap_or_else(PoisonError::into_inner).get(name).cloned())
    }

    async fn put(&self, name: &str, _label: &str, secret: &Secret) -> Result<(), Failure> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).insert(name.to_owned(), secret.clone());
        Ok(())
    }

    async fn forget(&self, name: &str) -> Result<(), Failure> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).remove(name);
        Ok(())
    }
}
