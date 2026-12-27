//! For computers without a desktop or without a keyring.

use async_trait::async_trait;
use tactotum_protocol::{Failure, Secret};

use crate::store::failure;
use crate::world::{Desktop, DesktopNotice, Keyring, OnDesktop};

/// Nobody sees a notice.
#[derive(Debug, Clone, Copy)]
pub struct NoDesktop;

#[async_trait]
impl Desktop for NoDesktop {
    async fn notice(&self, _notice: DesktopNotice) -> Option<Box<dyn OnDesktop>> {
        None
    }

    async fn stay_awake(&self, _why: &str) -> Option<Box<dyn Send>> {
        None
    }
}

/// Nothing is kept. There is no way round: a secret is never written into a file.
#[derive(Debug, Clone, Copy)]
pub struct NoKeyring;

#[async_trait]
impl Keyring for NoKeyring {
    async fn is_there(&self) -> bool {
        false
    }

    async fn get(&self, _name: &str) -> Result<Option<Secret>, Failure> {
        Ok(None)
    }

    async fn put(&self, _name: &str, _label: &str, _secret: &Secret) -> Result<(), Failure> {
        Err(failure("there is no keyring on this computer", "Install and open KWallet or GNOME Keyring."))
    }

    async fn forget(&self, _name: &str) -> Result<(), Failure> {
        Ok(())
    }
}
