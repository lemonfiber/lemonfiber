//! A run's settings, read again as each of its commands begins.
//!
//! A run may outlast what it started with: a web surface serves a machine nobody has
//! set up, is walked through setup, and goes on serving it. What setup wrote, and what
//! any later change writes, is what the next command is carried out against, and what the
//! next wake of a job that goes on for months is. Settings that cannot be read are never
//! taken for settings nobody made: the command is refused, and the wake does nothing.

use std::sync::Arc;

use crate::config::{Settings, Surroundings};
use crate::error::{Diagnose as _, Problem};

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
    /// reads them from nowhere. What it answers with is one reading: nothing written after
    /// it reaches what is carried out against it.
    ///
    /// # Errors
    ///
    /// Returns a [`Problem`] where a file they are kept in is there and cannot be read.
    pub(crate) async fn as_it_stands(&self, filing: bool) -> Result<Arc<Self>, Box<Problem>> {
        if filing {
            self.filed().await;
        }
        let mut now = self.clone();
        let Some(around) = &self.around else {
            return Ok(Arc::new(now));
        };
        now.settings =
            Settings::as_they_stand(self, around).map_err(|failure| Box::new(failure.problem()))?;
        if now.settings.reaching != self.settings.reaching {
            now.validator = live(
                &now.seams.http,
                Arc::clone(&now.seams.nntp),
                now.settings.reaching.clone(),
            );
        }
        Ok(Arc::new(now))
    }

    /// This context as one wake of a job that goes on finds its settings, or nothing where
    /// they cannot be read: that is said, and the wake does nothing.
    pub(crate) async fn at_a_wake(&self) -> Option<Arc<Self>> {
        match self.as_it_stands(true).await {
            Ok(now) => Some(now),
            Err(problem) => {
                self.narrator
                    .say(&format!(
                        "nothing was done at this wake: {}",
                        problem.summary
                    ))
                    .await;
                None
            }
        }
    }
}

#[cfg(test)]
mod tests;
