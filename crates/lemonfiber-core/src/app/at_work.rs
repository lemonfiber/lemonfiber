//! Which containers of this machine's stack a command of lemonfiber's own is bringing up or
//! taking down now.
//!
//! The engine reports a container that is created and not started yet, and one a stop ended,
//! the way it reports one that fell over. So each command that makes containers, and each
//! that ends them, holds a lock while it runs, and a reading made meanwhile knows the two
//! apart: a container not started yet is on its way while one is made, and one that ended
//! is on its way only where the command names it. The operating system lets go of a lock
//! with the process holding it, so a file left in the directory counts for nothing.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use tokio::sync::mpsc::{channel, Receiver, Sender};

use super::Ctx;
use crate::config::held::{shared_elsewhere, Hold};
use crate::config::paths::RUN_LOCKS;
use crate::docker::{Service, State};
use crate::ports::process::{Failure, Output, Progress, Runner};
use crate::stack::compose::Action;

/// The lock of a command that makes containers and starts them.
const MAKING: &str = "compose.making";

/// The lock of a command that ends every container it reaches, naming none.
const EVERY: &str = "compose.ending";

/// What the lock of a command that ends the containers of one service ends in, after the
/// service's id.
const ENDS: &str = ".ends";

/// How many lines of a streamed command wait to be read.
const WAITING: usize = 64;

/// Where the lock of a command making containers is, for the settings file `env`.
pub(crate) fn making(env: &Path) -> PathBuf {
    env.with_file_name(RUN_LOCKS).join(MAKING)
}

/// Where the lock of a command ending the containers of `service` is.
pub(crate) fn ending(env: &Path, service: &str) -> PathBuf {
    env.with_file_name(RUN_LOCKS)
        .join(format!("{service}{ENDS}"))
}

/// Where the lock of a command ending every container it reaches is.
fn every(env: &Path) -> PathBuf {
    env.with_file_name(RUN_LOCKS).join(EVERY)
}

/// What the commands of lemonfiber's own that run now are doing to the stack.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Working {
    /// Whether containers are being made and started.
    making: bool,
    /// Whether every container is being ended.
    every: bool,
    /// The services whose containers are being ended.
    ending: BTreeSet<String>,
}

impl Working {
    /// What they are doing now.
    pub(crate) fn now(ctx: &Ctx) -> Self {
        let Some(env) = ctx.settings.env_file.as_deref() else {
            return Self::default();
        };
        Self {
            making: shared_elsewhere(&making(env)),
            every: shared_elsewhere(&every(env)),
            ending: std::fs::read_dir(env.with_file_name(RUN_LOCKS))
                .into_iter()
                .flatten()
                .flatten()
                .filter_map(|entry| {
                    let name = entry.file_name();
                    let service = name.to_str()?.strip_suffix(ENDS)?;
                    shared_elsewhere(&entry.path()).then(|| service.to_owned())
                })
                .collect(),
        }
    }

    /// What they were doing then or are doing now, for a listing made between the two.
    pub(crate) fn or_now(mut self, ctx: &Ctx) -> Self {
        let now = Self::now(ctx);
        self.making |= now.making;
        self.every |= now.every;
        self.ending.extend(now.ending);
        self
    }

    /// Whether how `service` stands is this work's own doing.
    fn accounts_for(&self, service: &Service) -> bool {
        let ended = self.every || self.ending.contains(&service.id);
        if never_ran(service) {
            return self.making || ended;
        }
        ended && (service.state == State::Failed || !service.state.settled())
    }

    /// The id of each of `services` that is on its way up or down, those whose container is
    /// created and not started read as starting.
    pub(crate) fn on_their_way(&self, services: &mut [Service]) -> BTreeSet<String> {
        let mut ids = BTreeSet::new();
        for service in services {
            if self.accounts_for(service) {
                if never_ran(service) {
                    service.state = State::Starting;
                }
                ids.insert(service.id.clone());
            }
        }
        ids
    }
}

/// Whether the container of `service` is created and never ran, which is the one failure
/// the engine gives no exit code for.
fn never_ran(service: &Service) -> bool {
    service.state == State::Failed && service.exit.is_none()
}

/// Where `action` stops the containers of `addressed`, the lock of each, held from here
/// until it is written down that lemonfiber stopped them.
pub(crate) fn begun(ctx: &Ctx, action: &Action, addressed: &[String]) -> Vec<Hold> {
    let env = ctx.settings.env_file.as_deref();
    env.filter(|_| matches!(action, Action::Stop(_)))
        .map(|env| taken(env, addressed.iter().map(|one| ending(env, one))))
        .unwrap_or_default()
}

/// Each lock at `paths` beside `env`, held, where the directory `env` lies in is there.
///
/// Any number of commands hold one at once, so none waits for another.
fn taken(env: &Path, paths: impl IntoIterator<Item = PathBuf>) -> Vec<Hold> {
    if !env.parent().is_some_and(Path::is_dir) {
        return Vec::new();
    }
    paths
        .into_iter()
        .filter_map(|path| Hold::shared(&path))
        .collect()
}

/// `runner`, holding the locks beside `env` for as long as each Compose command runs that
/// makes containers or ends them.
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
    /// The locks held for `argv`.
    fn held(&self, argv: &[String]) -> Vec<Hold> {
        taken(&self.env, locks(&self.env, argv))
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
        streamed(self, argv).await
    }
}

/// `argv` streamed, its locks held until the stream ends or nobody reads it any more.
async fn streamed(marking: &Marking, argv: &[String]) -> Result<Receiver<Progress>, Failure> {
    let held = marking.held(argv);
    let said = marking.runner.stream(argv).await?;
    if held.is_empty() {
        return Ok(said);
    }
    let (sender, receiver) = channel(WAITING);
    tokio::spawn(passed_on(said, sender, held));
    Ok(receiver)
}

/// Sends on all `said` brings, and lets go of the locks before the stream ends.
async fn passed_on(mut said: Receiver<Progress>, sender: Sender<Progress>, _held: Vec<Hold>) {
    while let Some(progress) = said.recv().await {
        if sender.send(progress).await.is_err() {
            break;
        }
    }
}

/// The locks of the Compose command `argv`: none where it neither makes a container nor
/// ends one.
fn locks(env: &Path, argv: &[String]) -> Vec<PathBuf> {
    let is = |actions: &[Action]| {
        subcommand(argv).is_some_and(|named| actions.iter().any(|one| one.name() == named))
    };
    if is(&[Action::Up, Action::Create(Vec::new())]) {
        return vec![making(env)];
    }
    let ends = [
        Action::Down,
        Action::Stop(Vec::new()),
        Action::Remove(Vec::new()),
        Action::Restart(Vec::new()),
    ];
    if !is(&ends) {
        return Vec::new();
    }
    let named: Vec<PathBuf> = argv
        .iter()
        .skip_while(|word| *word != "--")
        .skip(1)
        .map(|service| ending(env, service))
        .collect();
    if named.is_empty() {
        return vec![every(env)];
    }
    named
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
