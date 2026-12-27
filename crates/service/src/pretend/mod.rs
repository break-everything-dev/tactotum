//! A made-up phone, a made-up model and a made-up owner, to develop and to show Tactotum without a phone.
//!
//! The phone is that of `testkit`, and everything between it and the clients is real: the clock, the queue, the
//! guard, the store and the door.

mod phone;
mod pilot;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use serde_json::json;
use tactotum_core::ports::{Abilities, Model, ModelError};
use tactotum_core::settings::ModelService;
use tactotum_core::task::{Allowed, Memory, Task, TaskId, WhenInUse};
use tactotum_models::Tried;
use tactotum_protocol::{Failure, ModelCard, Secret};
use tactotum_store::TaskFolder;
use tactotum_testkit::ScriptedModel;

use crate::clock::SystemClock;
use crate::real::NoDesktop;
use crate::store::told;
use crate::world::{Keyring, Minds, World};

pub use phone::PretendPhones;
pub use pilot::PretendPilot;

/// A made-up world.
pub fn world() -> World {
    world_with(Arc::new(PretendPhones::new()))
}

/// The same with a phone that somebody holds on to.
pub fn world_with(phones: Arc<PretendPhones>) -> World {
    World {
        phones,
        minds: Arc::new(PretendMinds),
        pilot: Arc::new(PretendPilot),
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
    let gems = "Open Gems and collect the daily reward. Remember how many gems there are.";
    let message = "Open Chatter and send Ada a good morning.";
    let bank = "Open the bank and look at the balance.";
    for task in [
        task("Evening lights", "every day at 19:30", lights),
        Task { memory: Memory::Own, ..task("Daily reward", "every day at 9:00", gems) },
        task("Good morning, Ada", "weekdays at 7:45", message),
        Task { enabled: false, ..task("Out of bounds", "every Friday at 18:00", bank) },
    ] {
        tasks.save(&task).map_err(told)?;
    }
    Ok(())
}

/// Models that say yes to everything.
#[derive(Debug, Clone, Copy)]
struct PretendMinds;

#[async_trait]
impl Minds for PretendMinds {
    fn model(
        &self,
        _: &ModelService,
        _: &str,
        _: Option<&Secret>,
        _: bool,
    ) -> Result<Arc<dyn Model>, Failure> {
        let abilities = Abilities { sees: true, ..Abilities::default() };
        Ok(Arc::new(ScriptedModel::rule(|_| Some(json!({ "yes": true }))).can(abilities)))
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
            model("made-up-vl:8b", true, 6, Some("Quick, and good enough for most tasks.")),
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
