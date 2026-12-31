//! Whether Compose is bringing containers of this machine's stack up or down now.
//!
//! The engine reports a container that is created and not started yet, and one stopped to
//! be created again, the way it reports one that fell over. Held while such a command
//! runs, by whichever run of lemonfiber runs it, so a reading made meanwhile does not take
//! a service on its way for one that broke. The operating system lets go of it with the
//! process, so a run that was killed leaves nothing behind.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use tokio::sync::mpsc::{channel, Receiver};

use super::Ctx;
use crate::config::held::Hold;
use crate::config::paths::RUN_LOCKS;
use crate::docker::{Service, State};
use crate::ports::process::{Failure, Output, Progress, Runner};
use crate::stack::compose::Action;

/// What the lock is called among those of the scheduled services, each of which is named
/// for its service and ends in `.lock`.
const LOCK: &str = "compose.at-work";

/// How many lines of a streamed command wait to be read.
const WAITING: usize = 64;

/// Where the lock is, for the settings file `env`.
pub(crate) fn lock(env: &Path) -> PathBuf {
    env.with_file_name(RUN_LOCKS).join(LOCK)
}

/// Whether Compose is changing which containers of the stack run, now.
pub(crate) fn standing(ctx: &Ctx) -> bool {
    ctx.settings
        .env_file
        .as_deref()
        .is_some_and(|env| crate::config::held::shared_elsewhere(&lock(env)))
}

/// The lock held from here, where there is a configuration to keep one beside: for a stop
/// whose containers read as failed until it is written down that lemonfiber stopped them.
pub(crate) fn begun(ctx: &Ctx) -> Option<Hold> {
    taken(ctx.settings.env_file.as_deref()?)
}

/// The lock beside `env`, held, where the directory `env` lies in is there.
fn taken(env: &Path) -> Option<Hold> {
    env.parent()
        .is_some_and(Path::is_dir)
        .then(|| Hold::shared(&lock(env)))
        .flatten()
}

/// Each of `services` whose container is created and not started, read as starting.
pub(crate) fn starting(services: &mut [Service]) {
    for service in services {
        if service.state == State::Failed && service.exit.is_none() {
            service.state = State::Starting;
        }
    }
}

/// `runner`, holding the lock beside `env` for as long as each Compose command runs that
/// changes which containers run.
pub(crate) fn over(runner: Arc<dyn Runner>, env: Option<&Path>) -> Arc<dyn Runner> {
    match env {
        Some(env) => Arc::new(Marking {
            runner,
            env: env.to_path_buf(),
        }),
        None => runner,
    }
}

struct Marking {
    runner: Arc<dyn Runner>,
    env: PathBuf,
}

impl Marking {
    /// The lock held for `argv`, where it is such a command.
    fn held(&self, argv: &[String]) -> Option<Hold> {
        changes(argv).then(|| taken(&self.env)).flatten()
    }
}

#[async_trait]
impl Runner for Marking {
    async fn run(&self, argv: &[String]) -> Result<Output, Failure> {
        let _held = self.held(argv);
        self.runner.run(argv).await
    }

    async fn run_with(&self, argv: &[String], env: &[(String, String)]) -> Result<Output, Failure> {
        let _held = self.held(argv);
        self.runner.run_with(argv, env).await
    }

    async fn stream(&self, argv: &[String]) -> Result<Receiver<Progress>, Failure> {
        let held = self.held(argv);
        let mut said = self.runner.stream(argv).await?;
        if held.is_none() {
            return Ok(said);
        }
        let (sender, receiver) = channel(WAITING);
        tokio::spawn(async move {
            let _held = held;
            while let Some(progress) = said.recv().await {
                if sender.send(progress).await.is_err() {
                    break;
                }
            }
        });
        Ok(receiver)
    }
}

/// Whether `argv` is a Compose command that brings containers up or takes them down.
fn changes(argv: &[String]) -> bool {
    let changing = [
        Action::Up,
        Action::Down,
        Action::Stop(Vec::new()),
        Action::Remove(Vec::new()),
        Action::Create(Vec::new()),
        Action::Restart(Vec::new()),
    ];
    subcommand(argv).is_some_and(|named| changing.iter().any(|action| action.name() == named))
}

/// The Compose subcommand `argv` runs, each option before it taking one value.
fn subcommand(argv: &[String]) -> Option<&str> {
    let mut words = argv.iter().skip_while(|word| *word != "compose").skip(1);
    loop {
        let word = words.next()?;
        if !word.starts_with("--") {
            return Some(word);
        }
        words.next()?;
    }
}

#[cfg(test)]
mod tests;
