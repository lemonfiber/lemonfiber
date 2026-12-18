//! The metrics renderer, holding the dashboards it was last provisioned with, or refusing
//! every call where a test makes it.

use std::sync::{Mutex, PoisonError};

use async_trait::async_trait;
use lemonfiber_ports::service::{Dashboard, Failure, Handed, Provisioning, Rendering};

/// What its refusals name it as.
const RENDERER: &str = "the renderer";

/// A renderer holding what it was last provisioned with, and every provisioning it was asked.
#[derive(Default)]
pub struct Held {
    /// Every provisioning it was asked, rehearsed or not, the oldest first.
    asked: Mutex<Vec<Provisioning>>,
    /// Whether it refuses every call.
    refusing: bool,
}

impl Held {
    /// A renderer refusing every call, keeping each provisioning it was asked.
    #[must_use]
    pub fn refusing() -> Self {
        Self {
            refusing: true,
            ..Self::default()
        }
    }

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

    /// `value`, or its refusal where it refuses every call.
    fn answered<T>(&self, value: T) -> Result<T, Failure> {
        if self.refusing {
            return Err(Failure::Refused {
                service: RENDERER.to_owned(),
                detail: "it refused".to_owned(),
            });
        }
        Ok(value)
    }
}

#[async_trait]
impl Rendering for Held {
    async fn dashboards(&self) -> Result<Vec<Dashboard>, Failure> {
        self.answered(self.held())
    }

    async fn provision(&self, provisioning: &Provisioning) -> Result<Handed, Failure> {
        crate::noted(&self.asked, provisioning.clone());
        self.answered(Handed::Changed)
    }
}
