//! What a watch goes by: the settings as last read, and what its forms hold under them.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use futures_util::future::join_all;
use tokio::runtime::Handle;

use crate::error::Problem;
use crate::model::{Unguarded, Unstopped};
use crate::ports::docker::{Container, Lifecycle};
use crate::stack::compose::Action;

use super::super::ctx::{unanswered, Wakes};
use super::super::engine::{invocation, lifecycle};
use super::super::watcher::covering::GUARD;
use super::super::Ctx;
use super::asking::{Asking, PATIENCE};
use super::recording;

/// How long the project is given to stop as one.
const PROJECT: Duration = Duration::from_secs(120);

/// How long one container is given to stop, and the engine to say what runs.
const CONTAINER: Duration = Duration::from_secs(60);

/// What stops a container.
const STOP: &str = "stop";

/// Where Docker Desktop may say this machine's own paths are, inside the machine it runs.
const DESKTOP: [&str; 2] = ["/host_mnt", "/run/desktop/mnt/host"];

/// One reading of the settings, with the services the forms come to under it.
struct Reading {
    ctx: Arc<Ctx>,
    forms: Vec<String>,
    services: Option<Vec<String>>,
}

/// The forms a guard told `told` guards now: those, or the ones last started where it was
/// told none.
pub(super) fn guarding(ctx: &Ctx, told: &[String]) -> Vec<String> {
    if told.is_empty() {
        crate::autostart::run::load(ctx).last_run().to_vec()
    } else {
        told.to_vec()
    }
}

/// The settings a watch goes by, which stay the last ones it could read.
pub(super) struct Held<'a> {
    run: &'a Ctx,
    told: &'a [String],
    wakes: Wakes<'a>,
    reading: Asking<'a, Option<Result<Reading, Box<Problem>>>>,
    last: Reading,
}

impl<'a> Held<'a> {
    /// The settings `run` holds, for a watch over the forms `told`, or over the ones last
    /// started where none are. What they come to is not known yet where the settings do not
    /// answer in time.
    pub(super) async fn of(run: &'a Ctx, told: &'a [String]) -> Self {
        let wakes = Wakes::of(run, GUARD).await;
        let held = Arc::new(run.clone().by_itself());
        let (ctx, named) = (Arc::clone(&held), told.to_vec());
        let at = Handle::current();
        let reaching = tokio::task::spawn_blocking(move || at.block_on(over(ctx, &named)));
        let last = tokio::time::timeout(PATIENCE, reaching).await;
        Self {
            run,
            told,
            wakes,
            reading: Asking::new(),
            last: last.ok().and_then(Result::ok).unwrap_or_else(|| Reading {
                forms: told.to_vec(),
                services: None,
                ctx: held,
            }),
        }
    }

    /// The forms guarded, as last read.
    pub(super) fn forms(&self) -> &[String] {
        &self.last.forms
    }

    /// The context to go by now.
    pub(super) fn ctx(&self) -> &Ctx {
        &self.last.ctx
    }

    /// Read the settings again, and whether they could be.
    pub(super) async fn read(&mut self) -> bool {
        let (run, told) = (self.run, self.told);
        let answer = self.reading.answer(|| {
            let (run, told) = (run.clone(), told.to_vec());
            async move {
                let at = Handle::current();
                let reading = move || at.block_on(read(&run, &told));
                tokio::task::spawn_blocking(reading).await.ok()
            }
        });
        let read = answer.await.flatten();
        let env = run.settings.env_file.as_deref();
        let read = read.unwrap_or_else(|| Err(unanswered(env)));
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
        let before = running(self.ctx()).await;
        if before.as_ref().is_none_or(|ran| !ran.is_empty()) {
            recording::guarded(self.ctx()).await;
        }
        let down = readable && self.brought_down().await;
        let after = if down {
            running(self.ctx()).await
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
        recording::recorded(ctx, recording::WATCH, &services).await;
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
        parted(self.last.services.as_deref(), running)
    }

    async fn brought_down(&self) -> bool {
        let action = Action::Stop(Vec::new());
        let stopping = Box::pin(lifecycle(self.ctx(), self.forms(), &action));
        matches!(
            tokio::time::timeout(PROJECT, stopping).await,
            Ok(Ok(report)) if report.status == Some(0)
        )
    }

    /// What the forms come to, where it was read.
    pub(super) fn services(&self) -> Option<Vec<String>> {
        self.last.services.clone()
    }
}

/// `running` as those of `services`, or every one where they are not known, and the others.
fn parted(
    services: Option<&[String]>,
    running: Vec<Container>,
) -> (Vec<Container>, Vec<Container>) {
    running
        .into_iter()
        .partition(|one| services.is_none_or(|services| services.contains(&one.service)))
}

/// Whether none of `services` runs, nor anything else of the project over `lost`, or nothing
/// where the engine does not say.
pub(super) async fn idle(ctx: &Ctx, services: Option<&[String]>, lost: &Path) -> Option<bool> {
    let (theirs, beside) = parted(services, running(ctx).await?);
    Some(theirs.is_empty() && !beside.iter().any(|one| lies_on(one, lost)))
}

/// Each running container of the project, or nothing where the engine does not say.
pub(super) async fn running(ctx: &Ctx) -> Option<Vec<Container>> {
    let project = &ctx.settings.project;
    let listing = ctx.seams.engine.list(project);
    let listed = tokio::time::timeout(CONTAINER, listing).await.ok()?.ok()?;
    let ours = |one: &Container| one.project == *project && runs(one);
    Some(listed.into_iter().filter(ours).collect())
}

/// What a stop came to.
#[derive(Default)]
pub(in crate::app) struct Halt {
    /// Whether the engine said what runs, and none of it was left running.
    pub(super) stopped: bool,
    /// Each service that ran and was stopped.
    pub(in crate::app) services: Vec<String>,
    /// Each service that was left running, with why.
    pub(in crate::app) unstopped: Vec<Unstopped>,
    /// Each service outside the forms that still mounts what was lost.
    pub(in crate::app) outside: Vec<Unguarded>,
}

impl Halt {
    /// Whether nothing was found running over what was lost.
    pub(in crate::app) fn found_nothing(&self) -> bool {
        self.services.is_empty() && self.unstopped.is_empty() && self.outside.is_empty()
    }

    /// What was stopped, what could not be, and what still runs over what was lost, a sentence
    /// each.
    pub(in crate::app) fn said(&self) -> Vec<String> {
        let mut said = Vec::new();
        if !self.services.is_empty() {
            said.push(format!("Stopped: {}", self.services.join(", ")));
        }
        said.extend(
            self.unstopped
                .iter()
                .map(|one| format!("{} could not be stopped: {}", one.service, one.because)),
        );
        said.extend(self.outside.iter().map(|one| {
            let stops = one.command.join(" ");
            format!("{} still runs over it; {stops} stops it", one.service)
        }));
        said
    }
}

/// The services of `containers`, without each that is among `unstopped`.
pub(super) fn named(containers: &[Container], unstopped: &[Unstopped]) -> Vec<String> {
    let services: BTreeSet<&String> = containers.iter().map(|one| &one.service).collect();
    services
        .into_iter()
        .filter(|service| unstopped.iter().all(|left| left.service != **service))
        .cloned()
        .collect()
}

/// What stops `container` alone.
pub(super) fn stopping(ctx: &Ctx, container: &Container) -> Vec<String> {
    telling(ctx, STOP, container)
}

/// What has `docker` do `what` to `container` alone.
fn telling(ctx: &Ctx, what: &str, container: &Container) -> Vec<String> {
    let mut argv = ctx.settings.docker.command();
    argv.extend([what.to_owned(), container.id.clone()]);
    argv
}

/// Stop `container` by its id, waiting only so long for it.
pub(super) async fn stopped(ctx: &Ctx, container: &Container) -> Result<(), Unstopped> {
    ran(ctx, STOP, container).await
}

/// Do `what` to `container` by its id, waiting only so long for it to stop.
pub(super) async fn ran(ctx: &Ctx, what: &str, container: &Container) -> Result<(), Unstopped> {
    let argv = telling(ctx, what, container);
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

async fn read(run: &Ctx, told: &[String]) -> Result<Reading, Box<Problem>> {
    Ok(over(run.at_a_wake().await?, told).await)
}

/// What a guard told `told` goes by under `ctx`.
async fn over(ctx: Arc<Ctx>, told: &[String]) -> Reading {
    let forms = guarding(&ctx, told);
    Reading {
        services: reached(&ctx, &forms).await,
        forms,
        ctx,
    }
}

/// The services a stop of `forms` reaches, where that can be told.
pub(super) async fn reached(ctx: &Ctx, forms: &[String]) -> Option<Vec<String>> {
    let rehearsed = ctx.clone().rehearsing();
    invocation(&rehearsed, forms, &Action::Stop(Vec::new()))
        .await
        .ok()
        .map(|invocation| invocation.addressed)
}

pub(super) const fn runs(container: &Container) -> bool {
    matches!(
        container.lifecycle,
        Lifecycle::Running | Lifecycle::Restarting | Lifecycle::Paused
    )
}

/// Whether `container` mounts something on `root`, named as this machine does or as Docker
/// Desktop does.
pub(super) fn lies_on(container: &Container, root: &Path) -> bool {
    let named = [Some(root.to_path_buf()), on_a_drive(root)];
    container.mounts.iter().any(|mount| {
        said(&mount.source)
            .any(|source| named.iter().flatten().any(|root| source.starts_with(root)))
    })
}

/// `source` as the engine says it, and without the name Docker Desktop has for this machine.
fn said(source: &Path) -> impl Iterator<Item = PathBuf> + '_ {
    let inside = DESKTOP
        .iter()
        .filter_map(|desktop| source.strip_prefix(desktop).ok())
        .map(|rest| Path::new("/").join(rest));
    std::iter::once(source.to_path_buf()).chain(inside)
}

/// Each path of this machine `source` may be, with `/d/Media` as `D:\Media` too.
pub(super) fn here(source: &Path) -> Vec<PathBuf> {
    said(source)
        .flat_map(|one| {
            let lettered = lettered(&one);
            std::iter::once(one).chain(lettered)
        })
        .collect()
}

/// `path` as the lettered drive its first directory names, where that is one letter.
fn lettered(path: &Path) -> Option<PathBuf> {
    let (letter, rest) = path.to_str()?.strip_prefix('/')?.split_once('/')?;
    let named = letter.len() == 1 && letter.chars().all(|one| one.is_ascii_alphabetic());
    named.then(|| {
        PathBuf::from(format!(
            "{}:\\{}",
            letter.to_ascii_uppercase(),
            rest.replace('/', "\\")
        ))
    })
}

/// `root` on a lettered drive, as `D:\Media`, the way Docker Desktop names it beneath its own
/// mount of this machine, as `/d/Media`; nothing where it is on none.
fn on_a_drive(root: &Path) -> Option<PathBuf> {
    let named = root.to_str()?;
    let (letter, rest) = named.split_once(':')?;
    let lettered = letter.len() == 1 && letter.chars().all(|one| one.is_ascii_alphabetic());
    lettered.then(|| {
        PathBuf::from(format!(
            "/{}{}",
            letter.to_ascii_lowercase(),
            rest.replace('\\', "/")
        ))
    })
}
