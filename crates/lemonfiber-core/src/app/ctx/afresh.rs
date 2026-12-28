//! A run's settings, read again as each of its commands begins.
//!
//! A run may outlast what it started with: a web surface serves a machine nobody has
//! set up, is walked through setup, and goes on serving it. What setup wrote, and what
//! any later change writes, is what the next command is carried out against, and what the
//! next wake of a job that goes on for months is. Settings that cannot be read are never
//! taken for settings nobody made: the command is refused, and the wake does nothing.

use std::sync::Arc;

use crate::app::hosting::waking::{reason, Waking};
use crate::app::watcher::covering::Job;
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
}

/// The wakes of a job that goes on, each with the settings as they stand at it, and what
/// each came to kept.
pub(crate) struct Wakes<'a> {
    ctx: &'a Ctx,
    /// Why the last wake was left out, where it was.
    unread: Option<String>,
    /// What the job keeps of them.
    waking: Waking<'a>,
}

impl<'a> Wakes<'a> {
    /// The wakes of `job`, which `ctx` began.
    pub(crate) async fn of(ctx: &'a Ctx, job: Job) -> Self {
        Self {
            ctx,
            unread: None,
            waking: Waking::begun(ctx, job).await,
        }
    }

    /// The context this wake goes by, or nothing where its settings cannot be read. The
    /// wake is then left out, which is kept as one that came to nothing and said once for
    /// as long as the reason stays the same.
    pub(crate) async fn next(&mut self) -> Option<Arc<Ctx>> {
        match self.ctx.as_it_stands(true).await {
            Ok(now) => {
                self.unread = None;
                Some(now)
            }
            Err(problem) => {
                self.waking.missed(reason(&problem));
                if self.unread.as_ref() != Some(&problem.summary) {
                    self.ctx
                        .narrator
                        .say(&format!(
                            "nothing is done at a wake until this is put right: {}",
                            problem.summary
                        ))
                        .await;
                    self.unread = Some(problem.summary);
                }
                None
            }
        }
    }

    /// The wake that went by `now` came to what it is for, or to nothing for `why`.
    pub(crate) async fn came_to(&mut self, now: &Ctx, why: Option<&'static str>) {
        match why {
            None => self.waking.completed(now).await,
            Some(why) => self.waking.missed(why),
        }
    }
}

#[cfg(test)]
mod tests;
