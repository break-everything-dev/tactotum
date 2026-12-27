//! Carries questions to services. One client for all of them, so that connections are used again.

use std::{
    net::{Ipv4Addr, Ipv6Addr, SocketAddr},
    time::Duration,
};

use reqwest::{Client, RequestBuilder, Response, StatusCode, header::RETRY_AFTER, redirect::Policy};
use serde_json::Value;
use tactotum_core::ports::ModelError;

use crate::address::Address;

/// To reach a service. If it is there, it answers at once.
const PATIENCE_TO_CONNECT: Duration = Duration::from_secs(5);
/// A busy service is asked once more if it does not want us to wait longer than this.
const LONGEST_WAIT: Duration = Duration::from_secs(20);
const USUAL_WAIT: Duration = Duration::from_secs(2);
/// More than this from a server about its troubles does not help anybody.
const LONGEST_COMPLAINT: usize = 200;

/// Both sides of the house door.
#[derive(Debug, Clone)]
pub struct Http {
    /// For services on this computer. Uses no proxy, whatever the environment says.
    near: Client,
    /// For all others. `None` if they must not be asked.
    far: Option<Client>,
}

/// A key for a service. Never shown.
#[derive(Clone)]
pub struct Key(String);

impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Key(…)")
    }
}

impl Key {
    /// Takes a key from the keyring, or none if it is empty.
    pub fn new(key: &str) -> Option<Self> {
        let key = key.trim();
        (!key.is_empty()).then(|| Self(key.to_owned()))
    }
}

/// Where in a request the key goes.
#[derive(Debug, Clone, Copy)]
pub enum Door {
    /// `Authorization: Bearer …`
    Bearer,
    /// In a header of this name.
    Header(&'static str),
}

/// A service that can be asked.
#[derive(Debug, Clone)]
pub struct Line {
    client: Client,
    address: Address,
    key: Option<Key>,
    door: Door,
    /// What people call the service.
    who: String,
    headers: &'static [(&'static str, &'static str)],
}

/// The service has answered, but not with what was wanted.
#[derive(Debug)]
pub enum Trouble {
    /// It does not like something about the question, and says what. Asking differently may help.
    Dislikes(String),
    /// Anything else.
    Final(ModelError),
}

impl From<Trouble> for ModelError {
    fn from(trouble: Trouble) -> Self {
        match trouble {
            Trouble::Dislikes(what) => Self::Other(what),
            Trouble::Final(error) => error,
        }
    }
}

impl Http {
    /// Gets ready to ask. `only_this_computer` means what it says: there is nothing then that could ask another.
    pub fn new(only_this_computer: bool) -> Result<Self, ModelError> {
        let broken = |_| ModelError::Other("The connection to the models cannot be set up".into());
        let client = || {
            Client::builder()
                .connect_timeout(PATIENCE_TO_CONNECT)
                .pool_idle_timeout(Duration::from_mins(5))
                .tcp_keepalive(Duration::from_secs(30))
                // A service that sends us elsewhere would get to see the key and the question.
                .redirect(Policy::none())
                .user_agent(concat!("tactotum/", env!("CARGO_PKG_VERSION")))
        };
        let loopback =
            [SocketAddr::from((Ipv4Addr::LOCALHOST, 0)), SocketAddr::from((Ipv6Addr::LOCALHOST, 0))];
        // Nobody is asked where "localhost" is.
        let near = client().no_proxy().resolve_to_addrs("localhost", &loopback).build().map_err(broken)?;
        let far = if only_this_computer { None } else { Some(client().build().map_err(broken)?) };
        Ok(Self { near, far })
    }

    /// The computer itself is all that may be asked.
    pub const fn only_this_computer(&self) -> bool {
        self.far.is_none()
    }

    /// A line to a service, or why there is none.
    pub fn line(
        &self,
        address: Address,
        who: String,
        key: Option<Key>,
        door: Door,
    ) -> Result<Line, ModelError> {
        let client = match (&self.far, address.is_near()) {
            (_, true) => self.near.clone(),
            (Some(far), false) => far.clone(),
            (None, false) => {
                return Err(ModelError::Other(format!(
                    "{who} is not on this computer, and the settings say that only this computer may be asked"
                )));
            }
        };
        Ok(Line { client, address, key, door, who, headers: &[] })
    }
}

impl Line {
    /// Sends these headers with everything.
    pub const fn with_headers(mut self, headers: &'static [(&'static str, &'static str)]) -> Self {
        self.headers = headers;
        self
    }

    /// What people call the service.
    pub fn who(&self) -> &str {
        &self.who
    }

    /// The name of the computer that is asked.
    pub fn host(&self) -> &str {
        self.address.host()
    }

    /// Reads something.
    pub async fn get(&self, path: &str, patience: Duration) -> Result<Value, Trouble> {
        self.send(|| self.client.get(self.address.with(path)), patience).await
    }

    /// Asks something.
    pub async fn post(&self, path: &str, body: &Value, patience: Duration) -> Result<Value, Trouble> {
        self.send(|| self.client.post(self.address.with(path)).json(body), patience).await
    }

    async fn send(&self, request: impl Fn() -> RequestBuilder, patience: Duration) -> Result<Value, Trouble> {
        let mut answer = self.once(&request, patience).await?;
        if is_busy(answer.status()) {
            let wait = retry_after(&answer);
            let how_long = wait.unwrap_or(USUAL_WAIT);
            if how_long > LONGEST_WAIT {
                return Err(Trouble::Final(ModelError::Busy(wait)));
            }
            tracing::info!(who = self.who, seconds = how_long.as_secs_f32(), "the service is busy");
            tokio::time::sleep(how_long).await;
            answer = self.once(&request, patience).await?;
        }
        let status = answer.status();
        if is_busy(status) {
            return Err(Trouble::Final(ModelError::Busy(retry_after(&answer))));
        }
        if status.is_success() {
            return answer.json().await.map_err(|error| Trouble::Final(self.lost(&error)));
        }
        let complaint = self.complaint(answer).await;
        tracing::debug!(who = self.who, %status, complaint, "the service has refused");
        Err(match status.as_u16() {
            401 | 403 => Trouble::Final(ModelError::NotAllowed(self.who.clone())),
            404 if complaint.to_lowercase().contains("model") => {
                Trouble::Final(ModelError::NoSuchModel(complaint))
            }
            400 | 422 => Trouble::Dislikes(format!("{} says: {complaint}", self.who)),
            _ => Trouble::Final(ModelError::Other(format!("{} says: {complaint}", self.who))),
        })
    }

    async fn once(
        &self,
        request: &impl Fn() -> RequestBuilder,
        patience: Duration,
    ) -> Result<Response, Trouble> {
        let mut request = request().timeout(patience);
        for (name, value) in self.headers {
            request = request.header(*name, *value);
        }
        if let Some(Key(key)) = &self.key {
            request = match self.door {
                Door::Bearer => request.bearer_auth(key),
                Door::Header(name) => request.header(name, key),
            };
        }
        request.send().await.map_err(|error| Trouble::Final(self.lost(&error)))
    }

    /// Why there is no answer. The text of `error` stays here, since it may contain addresses.
    fn lost(&self, error: &reqwest::Error) -> ModelError {
        if error.is_timeout() && !error.is_connect() {
            return ModelError::TooSlow;
        }
        if error.is_decode() {
            return ModelError::Nonsense(format!("{} has sent something else than JSON", self.who));
        }
        ModelError::Unreachable(self.who.clone())
    }

    /// What the service says about its refusal, fit to be shown to people and written to a log.
    async fn complaint(&self, answer: Response) -> String {
        let status = answer.status();
        let text = answer.text().await.unwrap_or_default();
        let said = serde_json::from_str::<Value>(&text).ok().and_then(|value| {
            let places = ["/error/message", "/error", "/message", "/detail", "/0/error/message"];
            places.iter().find_map(|place| value.pointer(place)?.as_str().map(ToOwned::to_owned))
        });
        let mut said = said.unwrap_or_else(|| format!("error {}", status.as_u16()));
        // Some services repeat the key that they do not like.
        if let Some(Key(key)) = &self.key {
            said = said.replace(key.as_str(), "…");
        }
        let clean = said.split_whitespace().collect::<Vec<_>>().join(" ");
        clean.chars().filter(|letter| !letter.is_control()).take(LONGEST_COMPLAINT).collect()
    }
}

/// Too many questions, or not enough computers. Anthropic has a number of its own for that.
fn is_busy(status: StatusCode) -> bool {
    matches!(status.as_u16(), 429 | 503 | 529)
}

fn retry_after(answer: &Response) -> Option<Duration> {
    let seconds: f64 = answer.headers().get(RETRY_AFTER)?.to_str().ok()?.trim().parse().ok()?;
    Duration::try_from_secs_f64(seconds).ok()
}
