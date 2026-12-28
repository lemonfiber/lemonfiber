//! A run's settings, read again as each of its commands begins.
//!
//! A run may outlast what it started with: a web surface serves a machine nobody has
//! set up, is walked through setup, and goes on serving it. What setup wrote, and what
//! any later change writes, is what the next command is carried out against.

use std::sync::Arc;

use crate::config::{Settings, Surroundings};

use super::{live, Ctx};

impl Ctx {
    /// The same context, reading its settings again from `around` as each command begins.
    #[must_use]
    pub fn surrounded_by(mut self, around: Surroundings) -> Self {
        self.around = Some(Arc::new(around));
        self
    }

    /// This context with its settings as they stand now, what the operator wrote to the
    /// environment file filed first where `filing` says so, and as it holds them where it
    /// reads them from nowhere.
    pub(crate) async fn as_it_stands(&self, filing: bool) -> Arc<Self> {
        if filing {
            self.filed().await;
        }
        let mut now = self.clone();
        let Some(around) = &self.around else {
            return Arc::new(now);
        };
        now.settings = Settings::read(Some(self), around);
        if now.settings.reaching != self.settings.reaching {
            now.validator = live(
                &now.seams.http,
                Arc::clone(&now.seams.nntp),
                now.settings.reaching.clone(),
            );
        }
        Arc::new(now)
    }
}

#[cfg(test)]
mod tests;
