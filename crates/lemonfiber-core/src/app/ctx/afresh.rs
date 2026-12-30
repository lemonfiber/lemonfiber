//! A run's settings, read again as each of its commands begins.
//!
//! A run may outlast what it started with: a web surface serves a machine nobody has
//! set up, is walked through setup, and goes on serving it. What setup wrote, and what
//! any later change writes, is what the next command is carried out against, and what the
//! next wake of a job that goes on for months is. Settings that cannot be read are never
//! taken for settings nobody made, and neither are settings this run has found and that
//! are gone: the command is refused, and the wake does nothing.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::runtime::Handle;

use crate::app::hosting::waking::{reason, Waking};
use crate::app::rehearsal::unsettled;
use crate::app::watcher::covering::Job;
use crate::app::Command;
use crate::config::paths::{SECRETS, SETTINGS};
use crate::config::store::Failure;
use crate::config::{Settings, Surroundings};
use crate::error::{Diagnose as _, Problem};
use crate::ports::Narrator;

use super::{live, Ctx};

/// How long settings are waited for before a run says that it waits.
const SAID_AFTER: Duration = Duration::from_secs(5);

/// How long a run that does not go on waits for them in all as it starts: a drive that was asleep
/// takes ten seconds and more to turn.
pub const STARTS_WITHIN: Duration = Duration::from_secs(30);

/// How long a command waits for them in all once its run has started, which is less than the ten
/// seconds a page of the web surface waits for its answer.
const BEGINS_WITHIN: Duration = Duration::from_secs(8);

/// What a run says once it has waited [`SAID_AFTER`] for its settings.
const WAITING: &str = "The settings do not answer yet; waiting";

/// What settings that do not answer mean for what this machine keeps running.
const MEANWHILE: &str = "nothing answered in time. Whatever lemonfiber starts on this machine \
     until they answer has not begun its work: a guard on your data location that starts now \
     guards nothing yet";

/// The problem of settings kept at `env` that do not answer.
pub(crate) fn unanswered(env: Option<&Path>) -> Box<Problem> {
    let failure = Failure::Unreadable {
        path: env.map(Path::to_path_buf).unwrap_or_default(),
        reason: MEANWHILE.to_owned(),
    };
    Box::new(failure.problem())
}

/// What a run that waits says of `problem`.
fn said_of(problem: &Problem) -> String {
    format!("{}: {MEANWHILE}. This begins once they do", problem.summary)
}

/// Where a run reads its settings again from, with each file of them it has found there.
pub struct Around {
    of: Surroundings,
    found: Mutex<BTreeSet<PathBuf>>,
}

impl Around {
    fn new(of: Surroundings) -> Self {
        let around = Self {
            of,
            found: Mutex::default(),
        };
        around.forgotten();
        around
    }

    /// Every file the settings are kept in.
    fn files(&self) -> Vec<PathBuf> {
        let env = self
            .of
            .paths
            .as_ref()
            .map(crate::config::paths::Paths::env_file);
        env.map(|env| {
            let beside = [SETTINGS, SECRETS].map(|name| env.with_file_name(name));
            [env].into_iter().chain(beside).collect()
        })
        .unwrap_or_default()
    }

    /// Hold every file that is there as found.
    ///
    /// # Errors
    ///
    /// [`Failure::Vanished`] for one that was found before and is not there.
    fn standing(&self) -> Result<(), Failure> {
        let mut found = self.found.lock().unwrap_or_else(PoisonError::into_inner);
        for file in self.files() {
            match file.try_exists() {
                Ok(true) => {
                    found.insert(file);
                }
                Ok(false) if found.contains(&file) => {
                    return Err(Failure::Vanished { path: file });
                }
                Ok(false) | Err(_) => {}
            }
        }
        Ok(())
    }

    /// Hold as found only what is there now.
    fn forgotten(&self) {
        self.found
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        let _ = self.standing();
    }
}

impl Ctx {
    /// The same context, reading its settings again from `around` as each command begins.
    #[must_use]
    pub fn surrounded_by(mut self, around: Surroundings) -> Self {
        self.around = Some(Arc::new(Around::new(around)));
        self
    }

    /// This context with its settings as they stand now, what the operator wrote to the
    /// environment file filed first where `filing` says so, and as it holds them where it
    /// reads them from nowhere. What it answers with is one reading: nothing written after
    /// it reaches what is carried out against it.
    ///
    /// # Errors
    ///
    /// Returns a [`Problem`] where a file they are kept in is there and cannot be read, or
    /// was there earlier in this run and is not any more.
    pub(crate) async fn as_it_stands(&self, filing: bool) -> Result<Arc<Self>, Box<Problem>> {
        self.standing()?;
        if filing {
            self.filed().await;
        }
        let mut now = self.clone();
        let Some(around) = &self.around else {
            return Ok(Arc::new(now));
        };
        now.settings = Settings::as_they_stand(self, &around.of)
            .map_err(|failure| Box::new(failure.problem()))?;
        self.standing()?;
        if now.settings.reaching != self.settings.reaching {
            now.validator = live(
                &now.seams.http,
                Arc::clone(&now.seams.nntp),
                now.settings.reaching.clone(),
            );
        }
        Ok(Arc::new(now))
    }

    /// What `reading` the settings kept at `env` comes to, apart from the run that asks, which a
    /// drive that never answers would hold up for ever. A wait is said to `narrator`. It ends after
    /// `within`, and where there is no such limit only once they answer.
    ///
    /// # Errors
    ///
    /// Returns a [`Problem`] where they do not answer in time.
    pub async fn answering<T: Send + 'static>(
        env: Option<&Path>,
        narrator: &dyn Narrator,
        within: Option<Duration>,
        reading: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T, Box<Problem>> {
        let mut reading = tokio::task::spawn_blocking(reading);
        let soon = tokio::time::timeout(SAID_AFTER, &mut reading).await;
        let read = if let Ok(read) = soon {
            read.ok()
        } else if let Some(within) = within {
            narrator.say(WAITING).await;
            let left = within.saturating_sub(SAID_AFTER);
            let later = tokio::time::timeout(left, reading).await;
            later.ok().and_then(Result::ok)
        } else {
            narrator.say(&said_of(&unanswered(env))).await;
            reading.await.ok()
        };
        read.ok_or_else(|| unanswered(env))
    }

    /// This context with its settings as they stand now, for `command` to be carried out
    /// against, waited for as long as `command` may wait.
    ///
    /// # Errors
    ///
    /// What [`Self::as_it_stands`] returns, and a [`Problem`] where they do not answer.
    pub(crate) async fn standing_for(&self, command: &Command) -> Result<Arc<Self>, Box<Problem>> {
        let filing = !unsettled(command);
        let (ctx, at) = (self.clone(), Handle::current());
        let ends = !command.goes_on() || self.dry_run;
        let within = ends.then_some(BEGINS_WITHIN);
        let env = self.settings.env_file.as_deref();
        let reading = move || at.block_on(ctx.as_it_stands(filing));
        Self::answering(env, self.narrator.as_ref(), within, reading).await?
    }

    /// The context one wake of a job that goes on goes by: the settings as they stand now,
    /// asked by the job itself.
    ///
    /// # Errors
    ///
    /// Where the settings cannot be read.
    pub(crate) async fn at_a_wake(&self) -> Result<Arc<Self>, Box<Problem>> {
        let now = self.as_it_stands(true).await?;
        Ok(Arc::new(Self::clone(&now).by_itself()))
    }

    /// Take the settings this run removed for settings nobody made.
    pub(crate) fn unset(&self) {
        if let Some(around) = &self.around {
            around.forgotten();
        }
    }

    fn standing(&self) -> Result<(), Box<Problem>> {
        self.around
            .as_ref()
            .map_or(Ok(()), |around| around.standing())
            .map_err(|failure| Box::new(failure.problem()))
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
        let read = self.ctx.at_a_wake().await;
        self.taken(read).await
    }

    /// What `read` holds, or nothing where a wake is left out for it.
    pub(crate) async fn taken<T>(&mut self, read: Result<T, Box<Problem>>) -> Option<T> {
        match read {
            Ok(now) => {
                self.unread = None;
                Some(now)
            }
            Err(problem) => {
                self.waking.missed(reason(&problem)).await;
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
            Some(why) => self.waking.missed(why).await,
        }
    }
}

#[cfg(test)]
mod tests;
