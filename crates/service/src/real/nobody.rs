//! For computers without a desktop.

use async_trait::async_trait;

use crate::world::{Desktop, DesktopNotice, OnDesktop};

/// Nobody sees a notice.
#[derive(Debug, Clone, Copy)]
pub struct NoDesktop;

#[async_trait]
impl Desktop for NoDesktop {
    async fn has_notices(&self) -> bool {
        false
    }

    async fn notice(&self, _notice: DesktopNotice) -> Option<Box<dyn OnDesktop>> {
        None
    }

    async fn stay_awake(&self, _why: &str) -> Option<Box<dyn Send>> {
        None
    }
}
