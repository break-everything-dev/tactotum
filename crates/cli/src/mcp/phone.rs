//! What an assistant does with the phone through the service, and what has to be remembered in between.

use std::collections::{HashMap, HashSet};

use serde_json::{Value, json};
use tactotum_core::gesture::{Gesture, Target};
use tactotum_core::phone::{Phone, PhoneId};
use tactotum_core::screen::{NodeId, Screen};
use tactotum_core::task::Allowed;
use tactotum_protocol::{Reply, Request, VERSION};
use tokio::sync::Mutex;

use super::screen::list;
use crate::client::{Client, Trouble};
use crate::commands::strange;

/// The longer side of a picture. Enough to read small print.
const PICTURE: u32 = 1280;

/// Parts of an answer.
pub type Content = Vec<Value>;
/// What came of a tool, or why it did not work, in words that a model can use.
pub type Outcome = Result<Content, String>;

/// The hands of an assistant.
pub struct Hands {
    allowed: Allowed,
    /// What each phone showed when it was looked at last. Numbers belong to it.
    seen: Mutex<HashMap<PhoneId, Screen>>,
    /// Phones that were locked before they were woken for the assistant.
    woken: Mutex<HashSet<PhoneId>>,
    /// The connection for everything that is done on a phone. The service knows by it what this assistant has written,
    /// and sends nothing else.
    line: Mutex<Option<Client>>,
}

/// Says why something does not work.
pub fn say(trouble: &Trouble) -> String {
    match trouble {
        Trouble::Failed(failure) => {
            let hint = failure.hint.as_deref().unwrap_or_default();
            format!("{} {hint}", failure.what).trim_end().to_owned()
        }
        other => other.to_string(),
    }
}

pub fn text(text: impl Into<String>) -> Content {
    vec![json!({ "type": "text", "text": text.into() })]
}

impl Hands {
    pub fn new(may_send: bool, may_delete: bool) -> Self {
        let allowed = Allowed { send: may_send, delete: may_delete, apps: Vec::new() };
        Self { allowed, seen: Mutex::default(), woken: Mutex::default(), line: Mutex::default() }
    }

    /// Asks the service. Each question has a connection of its own, so that several can be answered at the same time.
    pub async fn ask(&self, request: Request) -> Result<Reply, String> {
        let asked = async { Client::call_or_start().await?.ask(request).await };
        asked.await.map_err(|trouble| say(&trouble))
    }

    /// The phone that is meant, or the only one.
    pub async fn phone(&self, wanted: Option<&str>) -> Result<PhoneId, String> {
        let Reply::Phones(cards) = self.ask(Request::Phones).await? else { return Err(say(&strange())) };
        let phones: Vec<Phone> = cards.into_iter().map(|card| card.phone).collect();
        crate::commands::find_phone(phones, wanted).map_err(|trouble| say(&trouble))
    }

    /// Looks at the screen, and remembers what the numbers in the list mean.
    pub async fn look(&self, phone: &PhoneId, picture: bool) -> Outcome {
        let request = Request::Look { phone: phone.clone(), picture: picture.then_some(PICTURE) };
        let Reply::Seen { screen, picture } = self.ask(request).await? else { return Err(say(&strange())) };
        let mut content = text(list(&screen));
        self.seen.lock().await.insert(phone.clone(), *screen);
        content.extend(picture.map(|data| {
            // The first letters of a file in base64 tell what it is.
            let kind = if data.starts_with("iVBOR") { "image/png" } else { "image/jpeg" };
            json!({ "type": "image", "data": data, "mimeType": kind })
        }));
        Ok(content)
    }

    /// Does something and says what the screen shows then.
    pub async fn touch(&self, phone: &PhoneId, gesture: Gesture) -> Outcome {
        // The service looks again itself, and refuses what does not mean the same any more.
        let look = self.seen.lock().await.get(phone).map(|screen| screen.look);
        if look.is_none() && has_a_target(&gesture) {
            return Err("Call phone_screen first: numbers and places come from what it shows.".to_owned());
        }
        let allowed = Some(self.allowed.clone());
        let touch = Request::Touch { phone: phone.clone(), gesture, seen: None, look, allowed };
        self.act(touch).await.map_err(|trouble| say(&trouble))?;
        self.look(phone, false).await
    }

    async fn act(&self, touch: Request) -> Result<Reply, Trouble> {
        let mut line = self.line.lock().await;
        // The service may have begun anew. That is found out with something that can be asked twice.
        let is_there = match line.as_mut() {
            Some(client) => client.ask(Request::Hello { version: VERSION }).await.is_ok(),
            None => false,
        };
        if !is_there {
            *line = Some(Client::call_or_start().await?);
        }
        let client = line.as_mut().ok_or(Trouble::NotRunning)?;
        client.ask(touch).await
    }

    pub async fn wake(&self, phone: &PhoneId) -> Outcome {
        let before = self.ask(Request::Presence { phone: phone.clone() }).await?;
        self.ask(Request::Wake { phone: phone.clone() }).await?;
        if matches!(before, Reply::Presence(presence) if presence.locked || !presence.awake) {
            self.woken.lock().await.insert(phone.clone());
        }
        self.look(phone, false).await
    }

    pub async fn lock(&self, phone: &PhoneId) -> Outcome {
        self.ask(Request::Lock { phone: phone.clone() }).await?;
        self.woken.lock().await.remove(phone);
        Ok(text("The phone is locked."))
    }

    /// Locks the phones again that were woken.
    pub async fn let_go(&self) {
        for phone in self.woken.lock().await.drain() {
            // It may be gone, or in the hands of its owner.
            let _ = self.ask(Request::Lock { phone }).await;
        }
    }
}

/// Whether a gesture is meant for something that was shown.
const fn has_a_target(gesture: &Gesture) -> bool {
    matches!(
        gesture,
        Gesture::Tap(_)
            | Gesture::DoubleTap(_)
            | Gesture::Hold(_)
            | Gesture::Write { target: Some(_), .. }
            | Gesture::Scroll { target: Some(_), .. }
    )
}

/// The thing with this number in the list.
pub const fn thing(number: u32) -> Target {
    Target::Node(NodeId(number))
}
