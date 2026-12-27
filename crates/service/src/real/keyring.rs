//! The keyring of the desktop: `KWallet`, GNOME Keyring or whatever else offers the *Secret Service*.
//!
//! Secrets travel encrypted, even on the way to it, and nothing is kept here. If there is no keyring, there is no
//! other place either: see decision 6.

use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

use async_trait::async_trait;
use secret_service::{EncryptionType, Error, Item, SecretService};
use tactotum_protocol::{Failure, Secret};
use zeroize::Zeroizing;

use crate::store::failure;
use crate::world::Keyring;

/// A keyring that does not answer by then is none. While somebody types its password, it may take longer.
const PATIENCE: Duration = Duration::from_secs(10);
const TYPING: Duration = Duration::from_mins(2);

/// The keyring of the desktop.
#[derive(Debug, Clone)]
pub struct SystemKeyring {
    /// Two homes are two Tactotums, and do not see each other's secrets.
    home: String,
}

impl SystemKeyring {
    /// For the Tactotum with these settings.
    pub fn new(home: &Path) -> Self {
        Self { home: home.to_string_lossy().into_owned() }
    }

    /// How a secret is found again. This part is not encrypted, so it says no more than it has to.
    fn marks<'a>(&'a self, name: &'a str) -> HashMap<&'a str, &'a str> {
        HashMap::from([("application", "tactotum"), ("home", self.home.as_str()), ("name", name)])
    }

    /// How many secrets of this Tactotum there are.
    pub async fn count(&self) -> Result<usize, Failure> {
        let service = self.open().await?;
        let found = in_time(PATIENCE, service.search_items(self.all_marks())).await?;
        Ok(found.unlocked.len() + found.locked.len())
    }

    /// Forgets all of them.
    pub async fn forget_all(&self) -> Result<(), Failure> {
        self.forget_marked(self.all_marks()).await
    }

    fn all_marks(&self) -> HashMap<&str, &str> {
        HashMap::from([("application", "tactotum"), ("home", self.home.as_str())])
    }

    async fn forget_marked(&self, marks: HashMap<&str, &str>) -> Result<(), Failure> {
        let service = self.open().await?;
        let found = in_time(PATIENCE, service.search_items(marks)).await?;
        let all: Vec<&Item<'_>> = found.unlocked.iter().chain(&found.locked).collect();
        for item in all {
            in_time(TYPING, item.unlock()).await?;
            in_time(PATIENCE, item.delete()).await?;
        }
        Ok(())
    }

    async fn open(&self) -> Result<SecretService<'static>, Failure> {
        // A new session each time: the keyring may have been restarted, and this is not done often.
        in_time(PATIENCE, SecretService::connect(EncryptionType::Dh)).await
    }
}

async fn in_time<T>(patience: Duration, what: impl Future<Output = Result<T, Error>>) -> Result<T, Failure> {
    match tokio::time::timeout(patience, what).await {
        Ok(result) => result.map_err(|error| wrong(&error)),
        Err(_) => Err(failure("the keyring does not answer", "Open it, or log in again.")),
    }
}

fn wrong(error: &Error) -> Failure {
    match error {
        Error::Locked | Error::Prompt => failure("the keyring is locked", "Open it, and try again."),
        Error::Unavailable | Error::NoResult => {
            failure("there is no keyring on this computer", "Install and open KWallet or GNOME Keyring.")
        }
        // What the bus says may be anything, but never the secret: that is encrypted.
        other => {
            tracing::debug!(error = %tactotum_core::text::plain(&other.to_string(), 200), "the keyring refuses");
            failure("the keyring cannot be used", "Install and open KWallet or GNOME Keyring.")
        }
    }
}

#[async_trait]
impl Keyring for SystemKeyring {
    async fn is_there(&self) -> bool {
        let there = async {
            let service = self.open().await?;
            in_time(PATIENCE, service.get_default_collection()).await.map(drop)
        };
        there.await.is_ok()
    }

    async fn has(&self, name: &str) -> bool {
        let found = async {
            let service = self.open().await?;
            let found = in_time(PATIENCE, service.search_items(self.marks(name))).await?;
            Ok::<_, Failure>(!found.unlocked.is_empty() || !found.locked.is_empty())
        };
        found.await.unwrap_or(false)
    }

    async fn get(&self, name: &str) -> Result<Option<Secret>, Failure> {
        let service = self.open().await?;
        let found = in_time(PATIENCE, service.search_items(self.marks(name))).await?;
        let Some(item) = found.unlocked.first() else {
            // Nobody may be there to open it, so nobody is asked.
            return if found.locked.is_empty() { Ok(None) } else { Err(wrong(&Error::Locked)) };
        };
        let secret = Zeroizing::new(in_time(PATIENCE, item.get_secret()).await?);
        let text = std::str::from_utf8(&secret)
            .map_err(|_| failure("what is in the keyring makes no sense", None))?;
        Ok(Some(Secret(text.to_owned())))
    }

    async fn put(&self, name: &str, label: &str, secret: &Secret) -> Result<(), Failure> {
        let service = self.open().await?;
        let keyring = in_time(PATIENCE, service.get_default_collection()).await?;
        // The owner is here, and may be asked for the password of the keyring.
        in_time(TYPING, keyring.unlock()).await?;
        in_time(
            PATIENCE,
            keyring.create_item(label, self.marks(name), secret.0.as_bytes(), true, "text/plain"),
        )
        .await
        .map(drop)
    }

    async fn forget(&self, name: &str) -> Result<(), Failure> {
        self.forget_marked(self.marks(name)).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "needs a keyring that is open, see docs/service.md"]
    async fn a_secret_is_kept_replaced_and_forgotten() {
        let keyring = SystemKeyring::new(Path::new("/nonexistent/for-tests"));
        let other = SystemKeyring::new(Path::new("/nonexistent/another"));
        assert!(keyring.is_there().await);
        for secret in ["first", "sécond 2"] {
            keyring.put("code/test", "Tactotum: a test", &Secret(secret.into())).await.unwrap();
            assert_eq!(keyring.get("code/test").await.unwrap(), Some(Secret(secret.into())));
        }
        assert!(keyring.has("code/test").await && !other.has("code/test").await);
        assert_eq!((keyring.count().await.unwrap(), other.count().await.unwrap()), (1, 0));
        keyring.forget("code/test").await.unwrap();
        assert_eq!(keyring.get("code/test").await.unwrap(), None);
    }
}
