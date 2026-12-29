//! What a watch goes by: the settings as last read, and what its forms hold under them.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use futures_util::future::join_all;
use tokio::runtime::Handle;

use crate::config::store::Failure;
use crate::error::{Diagnose as _, Problem};
use crate::model::{Unguarded, Unstopped};
use crate::ports::docker::{Container, Lifecycle};
use crate::stack::compose::Action;

use super::super::ctx::Wakes;
use super::super::engine::{invocation, lifecycle};
use super::super::watcher::covering::GUARD;
use super::super::Ctx;
use super::asking::{Asking, PATIENCE};
use super::recording;

/// How long the project is given to stop as one.
const PROJECT: Duration = Duration::from_secs(120);

/// How long one container is given to stop, and the engine to say what runs.
const CONTAINER: Duration = Duration::from_secs(60);

/// Where Docker Desktop puts this machine's own paths.
const DESKTOP: &str = "/host_mnt";

/// One reading of the settings, with the services the forms come to under it.
struct Reading {
    ctx: Arc<Ctx>,
    services: Option<Vec<String>>,
}

/// The settings a watch goes by, which stay the last ones it could read.
pub(super) struct Held<'a> {
    run: &'a Ctx,
    forms: &'a [String],
    wakes: Wakes<'a>,
    reading: Asking<'a, Option<Result<Reading, Box<Problem>>>>,
    last: Reading,
}

impl<'a> Held<'a> {
    /// The settings `run` holds, for a watch over `forms`. What the forms come to is not known
    /// yet where the settings do not answer in time.
    pub(super) async fn of(run: &'a Ctx, forms: &'a [String]) -> Self {
        let wakes = Wakes::of(run, GUARD).await;
        let (ctx, named) = (run.clone(), forms.to_vec());
        let at = Handle::current();
        let reaching = move || at.block_on(reached(&ctx, &named));
        let reaching = tokio::task::spawn_blocking(reaching);
        let services = tokio::time::timeout(PATIENCE, reaching).await;
        Self {
            run,
            forms,
            wakes,
            reading: Asking::new(),
            last: Reading {
                services: services.ok().and_then(Result::ok).flatten(),
                ctx: Arc::new(run.clone()),
            },
        }
    }

    /// The context to go by now.
    pub(super) fn ctx(&self) -> &Ctx {
        &self.last.ctx
    }

    /// Read the settings again, and whether they could be.
    pub(super) async fn read(&mut self) -> bool {
        let (run, forms) = (self.run, self.forms);
        let answer = self.reading.answer(|| {
            let (run, forms) = (run.clone(), forms.to_vec());
            async move {
                let at = Handle::current();
                let reading = move || at.block_on(read(&run, &forms));
                tokio::task::spawn_blocking(reading).await.ok()
            }
        });
        let read = answer.await.flatten();
        let read = read.unwrap_or_else(|| Err(Box::new(unanswered(run).problem())));
        match self.wakes.taken(read).await {
            Some(now) => {
                self.last = now;
                true
            }
            None => false,
        }
    }

    /// The wake that went by the settings now held came to what it is for, or to nothing for
    /// `why`.
    pub(super) async fn came_to(&mut self, why: Option<&'static str>) {
        self.wakes.came_to(&self.last.ctx, why).await;
    }

    /// Stop every service the forms come to, now that `lost` is, and what came of it.
    ///
    /// Through the project while the settings can be read. Otherwise, and for what that left
    /// running, each container is stopped by its own id, which reads and writes no file.
    pub(super) async fn stop(&mut self, lost: &Path) -> Halt {
        let readable = self.read().await;
        let before = self.running().await;
        let down = readable && self.brought_down().await;
        let after = if down {
            self.running().await
        } else {
            before.clone()
        };
        let (left, beside) = self.guarded(after.unwrap_or_default());
        let ctx = self.ctx();
        let stops = join_all(left.iter().map(|one| stopped(ctx, one))).await;
        let unstopped: Vec<Unstopped> = stops.into_iter().filter_map(Result::err).collect();
        let listed = before.is_some();
        let (ran, _) = self.guarded(before.unwrap_or_default());
        let services = named(&ran, &unstopped);
        recording::recorded(ctx, &services).await;
        Halt {
            stopped: unstopped.is_empty() && (down || listed),
            services,
            unstopped,
            outside: beside
                .iter()
                .filter(|one| lies_on(one, lost))
                .map(|one| Unguarded {
                    service: one.service.clone(),
                    command: stopping(ctx, one),
                })
                .collect(),
        }
    }

    /// `running` as those of a service the forms come to, or every one where what they come
    /// to was never read, and the others.
    fn guarded(&self, running: Vec<Container>) -> (Vec<Container>, Vec<Container>) {
        let services = self.last.services.as_ref();
        running
            .into_iter()
            .partition(|one| services.is_none_or(|services| services.contains(&one.service)))
    }

    async fn brought_down(&self) -> bool {
        let action = Action::Stop(Vec::new());
        let stopping = Box::pin(lifecycle(self.ctx(), self.forms, &action));
        matches!(
            tokio::time::timeout(PROJECT, stopping).await,
            Ok(Ok(report)) if report.status == Some(0)
        )
    }

    /// Each running container of the project, or nothing where the engine does not say.
    async fn running(&self) -> Option<Vec<Container>> {
        let ctx = self.ctx();
        let project = &ctx.settings.project;
        let listing = ctx.seams.engine.list(project);
        let listed = tokio::time::timeout(CONTAINER, listing).await.ok()?.ok()?;
        let ours = |one: &Container| one.project == *project && runs(one);
        Some(listed.into_iter().filter(ours).collect())
    }
}

/// What a stop came to.
pub(super) struct Halt {
    /// Whether the engine said what runs, and none of it was left running.
    pub(super) stopped: bool,
    /// Each service that ran and was stopped.
    pub(super) services: Vec<String>,
    /// Each service that was left running, with why.
    pub(super) unstopped: Vec<Unstopped>,
    /// Each service outside the forms that still mounts what was lost.
    pub(super) outside: Vec<Unguarded>,
}

/// The services of `containers`, without each that is among `unstopped`.
fn named(containers: &[Container], unstopped: &[Unstopped]) -> Vec<String> {
    let services: BTreeSet<&String> = containers.iter().map(|one| &one.service).collect();
    services
        .into_iter()
        .filter(|service| unstopped.iter().all(|left| left.service != **service))
        .cloned()
        .collect()
}

/// What stops `container` alone.
fn stopping(ctx: &Ctx, container: &Container) -> Vec<String> {
    let mut argv = ctx.settings.docker.command();
    argv.extend(["stop".to_owned(), container.id.clone()]);
    argv
}

/// Stop `container` by its id, waiting only so long for it.
async fn stopped(ctx: &Ctx, container: &Container) -> Result<(), Unstopped> {
    let argv = stopping(ctx, container);
    let because = match tokio::time::timeout(CONTAINER, ctx.seams.runner.run(&argv)).await {
        Ok(Ok(output)) if output.succeeded() => return Ok(()),
        Ok(Ok(output)) => output.stderr.trim().to_owned(),
        Ok(Err(failure)) => failure.to_string(),
        Err(_) => format!("it had not stopped after {} seconds", CONTAINER.as_secs()),
    };
    Err(Unstopped {
        service: container.service.clone(),
        because,
    })
}

/// Whether a running container of the project mounts something on `root`, which one the
/// engine does not answer for is taken to.
pub(super) async fn used(ctx: &Ctx, root: &Path) -> bool {
    ctx.seams
        .engine
        .list(&ctx.settings.project)
        .await
        .map_or(true, |containers| {
            containers.iter().any(|one| runs(one) && lies_on(one, root))
        })
}

async fn read(run: &Ctx, forms: &[String]) -> Result<Reading, Box<Problem>> {
    let ctx = run.as_it_stands(true).await?;
    Ok(Reading {
        services: reached(&ctx, forms).await,
        ctx,
    })
}

/// The services a stop of `forms` reaches, where that can be told.
async fn reached(ctx: &Ctx, forms: &[String]) -> Option<Vec<String>> {
    let rehearsed = ctx.clone().rehearsing();
    invocation(&rehearsed, forms, &Action::Stop(Vec::new()))
        .await
        .ok()
        .map(|invocation| invocation.addressed)
}

const fn runs(container: &Container) -> bool {
    matches!(
        container.lifecycle,
        Lifecycle::Running | Lifecycle::Restarting | Lifecycle::Paused
    )
}

fn lies_on(container: &Container, root: &Path) -> bool {
    container.mounts.iter().any(|mount| {
        let source = &mount.source;
        let here = source.strip_prefix(DESKTOP);
        source.starts_with(root)
            || here.is_ok_and(|rest| Path::new("/").join(rest).starts_with(root))
    })
}

fn unanswered(run: &Ctx) -> Failure {
    Failure::Unreadable {
        path: run.settings.env_file.clone().unwrap_or_default(),
        reason: "nothing answered in time".to_owned(),
    }
}
