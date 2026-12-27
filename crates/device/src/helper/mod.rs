//! The connection to the helper on the phone.

mod start;
pub(crate) mod wire;

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, PoisonError, Weak,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, value::RawValue};
use tactotum_adb::{Device, Stream};
use tactotum_core::ports::PhoneError;
use tokio::{
    io::{AsyncWriteExt, ReadHalf, WriteHalf, split},
    sync::{Mutex as AsyncMutex, broadcast, oneshot},
    task::AbortHandle,
};

use wire::{Meaning, News};

type Reply = Result<(Box<RawValue>, Vec<u8>), PhoneError>;

/// Who waits for which answer. `None` when the connection is gone and nobody will answer any more.
type Waiting = Arc<Mutex<Option<HashMap<u64, oneshot::Sender<Reply>>>>>;

/// How often we say that we are still there. The helper gives up on us after three times as long.
const SIGN_OF_LIFE: Duration = Duration::from_secs(10);

/// A helper that runs on the phone, and our connection to it.
#[derive(Debug)]
pub(crate) struct Helper {
    writer: AsyncMutex<WriteHalf<Stream>>,
    waiting: Waiting,
    numbers: AtomicU64,
    listener: AbortHandle,
    /// What it can do on this phone.
    pub skills: Skills,
}

/// What the helper can do on this phone.
#[derive(Debug, Clone, Copy, Deserialize)]
pub(crate) struct Skills {
    /// Android lets it touch the screen. Some makers do not, unless a switch is turned on.
    pub can_touch: bool,
}

fn lost(why: impl std::fmt::Display) -> PhoneError {
    PhoneError::Lost(why.to_string())
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Helper {
    /// Connects to the helper on a phone, starting it if need be. News go to `news`; that it is lost, too, as
    /// `None`.
    pub(crate) async fn connect(
        device: &Device,
        news: broadcast::Sender<Option<News>>,
    ) -> Result<Self, PhoneError> {
        let stream = start::reach(device).await?;
        match Self::over(stream, news.clone()).await {
            // It was about to leave when we came. There will be another one.
            Err(PhoneError::Lost(_)) => Self::over(start::reach(device).await?, news).await,
            helper => helper,
        }
    }

    /// Speaks with a helper over a connection.
    pub(crate) async fn over(
        stream: Stream,
        news: broadcast::Sender<Option<News>>,
    ) -> Result<Self, PhoneError> {
        let (reader, writer) = split(stream);
        let waiting = Waiting::new(Mutex::new(Some(HashMap::new())));
        let listener = tokio::spawn(listen(reader, Arc::clone(&waiting), news)).abort_handle();
        let mut helper = Self {
            writer: AsyncMutex::new(writer),
            waiting,
            numbers: AtomicU64::new(1),
            listener,
            skills: Skills { can_touch: true },
        };
        helper.skills = helper.ask("hello", serde_json::json!({})).await?;
        Ok(helper)
    }

    /// The connection still stands, as far as we know.
    pub(crate) fn is_there(&self) -> bool {
        lock(&self.waiting).is_some()
    }

    /// Asks for something and understands the answer.
    pub(crate) async fn ask<T: DeserializeOwned>(&self, what: &str, details: Value) -> Result<T, PhoneError> {
        self.ask_with(what, details, &[]).await.map(|(answer, _)| answer)
    }

    /// Asks for something, with bytes that are not part of the words, and gets bytes back.
    pub(crate) async fn ask_with<T: DeserializeOwned>(
        &self,
        what: &str,
        mut details: Value,
        bytes: &[u8],
    ) -> Result<(T, Vec<u8>), PhoneError> {
        let id = self.numbers.fetch_add(1, Ordering::Relaxed);
        details["id"] = id.into();
        details["do"] = what.into();
        let (sender, answer) = oneshot::channel();
        match lock(&self.waiting).as_mut() {
            Some(waiting) => waiting.insert(id, sender),
            None => return Err(lost("the connection is gone")),
        };
        let forgotten = Forget { id, waiting: &self.waiting };
        {
            let mut writer = self.writer.lock().await;
            wire::write(&mut *writer, details.to_string().as_bytes(), bytes).await.map_err(lost)?;
        }
        let (words, bytes) = answer.await.map_err(|_| lost("the connection broke"))??;
        drop(forgotten);
        let answer = serde_json::from_str(words.get())
            .map_err(|error| PhoneError::Other(format!("the helper on the phone made no sense: {error}")))?;
        Ok((answer, bytes))
    }

    /// Says something that wants no answer.
    async fn say(&self, what: &str) -> Result<(), PhoneError> {
        let words = serde_json::json!({ "do": what }).to_string();
        wire::write(&mut *self.writer.lock().await, words.as_bytes(), &[]).await.map_err(lost)
    }

    /// Hangs up. The helper ends by itself a little later, unless somebody comes back. Because we have said good-bye,
    /// it leaves the phone as it is. If we vanish without a word, it locks what we have opened.
    pub(crate) async fn hang_up(&self) {
        let _ = self.say("bye").await;
        let _ = self.writer.lock().await.shutdown().await;
        self.listener.abort();
        lock(&self.waiting).take();
    }
}

/// Tells the helper again and again that we are still there, for as long as somebody needs it. It would not learn from
/// ADB for a long time that a laptop has gone out of reach of the Wi-Fi.
pub(crate) async fn stay_in_touch(helper: Weak<Helper>) {
    loop {
        tokio::time::sleep(SIGN_OF_LIFE).await;
        let Some(helper) = helper.upgrade() else { return };
        if helper.say("here").await.is_err() {
            return;
        }
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        self.listener.abort();
    }
}

/// Whoever stops waiting for an answer is taken off the list.
struct Forget<'a> {
    id: u64,
    waiting: &'a Waiting,
}

impl Drop for Forget<'_> {
    fn drop(&mut self) {
        if let Some(waiting) = lock(self.waiting).as_mut() {
            waiting.remove(&self.id);
        }
    }
}

/// Hands out what comes from the phone, until the connection ends.
async fn listen(mut reader: ReadHalf<Stream>, waiting: Waiting, news: broadcast::Sender<Option<News>>) {
    loop {
        let message = match wire::read(&mut reader).await {
            Ok(message) => message,
            Err(error) => {
                tracing::debug!(%error, "the helper has hung up");
                break;
            }
        };
        match wire::understand(&message.words) {
            Ok(Meaning::News(News::Log(line))) => {
                tracing::debug!(target: "helper", "{}", line.escape_debug());
            }
            Ok(Meaning::News(happened)) => {
                let _ = news.send(Some(happened)); // Nobody has to listen.
            }
            Ok(Meaning::Answer { id, answer }) => {
                let asker = lock(&waiting).as_mut().and_then(|waiting| waiting.remove(&id));
                if let Some(asker) = asker {
                    let _ = asker.send(answer.map(|words| (words, message.bytes)));
                }
            }
            Err(error) => tracing::warn!(%error, "the helper made no sense"),
        }
    }
    lock(&waiting).take(); // Everybody who still waits is told by this.
    let _ = news.send(None);
}
