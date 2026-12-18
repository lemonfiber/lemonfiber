//! The metrics renderer, holding the dashboards it was last provisioned with.

use std::sync::{Mutex, PoisonError};

use async_trait::async_trait;
use lemonfiber_ports::service::{Dashboard, Failure, Handed, Provisioning, Rendering};

/// A renderer holding what it was last provisioned with, and every provisioning it was asked.
#[derive(Default)]
pub struct Held {
    /// Every provisioning it was asked, rehearsed or not, the oldest first.
    asked: Mutex<Vec<Provisioning>>,
}

impl Held {
    /// Every provisioning it was asked, the oldest first.
    #[must_use]
    pub fn asked(&self) -> Vec<Provisioning> {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The dashboards of the last provisioning it was asked that was not a rehearsal.
    fn held(&self) -> Vec<Dashboard> {
        self.asked()
            .into_iter()
            .rfind(|provisioning| !provisioning.dry_run)
            .map(|provisioning| provisioning.dashboards)
            .unwrap_or_default()
    }
}

#[async_trait]
impl Rendering for Held {
    async fn dashboards(&self) -> Result<Vec<Dashboard>, Failure> {
        Ok(self.held())
    }

    async fn provision(&self, provisioning: &Provisioning) -> Result<Handed, Failure> {
        crate::noted(&self.asked, provisioning.clone());
        Ok(Handed::Changed)
    }
}
