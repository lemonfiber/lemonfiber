//! The one place a service is started: whether the data location it mounts is there is asked
//! right before the engine is told, and looked at again once it ran.
//!
//! A drive may go while an act fetches, backs up or waits, and what starts then runs over
//! whatever is left where the drive was. So every act that starts something hands its command
//! to a [`Launch`], whatever it asked before, and what a launch started over a drive that went
//! is stopped before anything else is done.

use std::path::PathBuf;
use std::time::Duration;

use tokio::sync::mpsc::Receiver;

use super::first;
use super::grounded::{self, mounted, Standing};
use super::recreated::Containers;
use super::registry::{self, Unrun};
use super::streaming::narrated;
use crate::app::watch::over::{self, Ended, Halt, Over};
use crate::app::Ctx;
use crate::error::codes::life::NO_DATA_LOCATION;
use crate::error::{Diagnose as _, Problem, Remedy, State};
use crate::plugin::Installed;
use crate::ports::process::{Failure, Output, Progress};
use crate::stack::compose::Action;

/// What the history calls what a launch did to what it had started.
const START: &str = "a start";

/// How long is left between the two times what runs over a drive that went is stopped.
const AGAIN: Duration = Duration::from_secs(2);

/// What a start stands on: where the data location its services mount was mounted right before
/// it ran, and each service that ran then.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Footing(Option<Held>);

#[derive(Debug, Clone, PartialEq, Eq)]
struct Held {
    root: PathBuf,
    point: Option<PathBuf>,
    /// Each service it starts that mounts the location.
    over: Vec<String>,
    /// Those of them that ran before it.
    ran: Vec<String>,
}

/// What came of a command that ran, and why the drive it ran over counts as gone, where it went
/// meanwhile.
pub(crate) struct Launched<Failing> {
    /// What the command came to.
    pub(crate) ran: Result<Output, Failing>,
    /// What is said of the drive that went, with what it stood under stopped.
    pub(crate) lost: Option<Box<Problem>>,
}

impl<Failing> Launched<Failing> {
    /// What the command came to.
    ///
    /// # Errors
    ///
    /// Where the drive it ran over went.
    pub(crate) fn whole(self) -> Result<Result<Output, Failing>, Box<Problem>> {
        self.lost.map_or(Ok(self.ran), Err)
    }
}

/// A start about to be run, over the services of it that mount the data location.
pub(crate) struct Launch<'a> {
    ctx: &'a Ctx,
    over: Vec<String>,
    ran: Vec<String>,
}

impl<'a> Launch<'a> {
    /// The start of `services`.
    pub(crate) fn of(ctx: &'a Ctx, services: &[String]) -> Self {
        Self {
            ctx,
            over: grounded::mounting(ctx, services),
            ran: Vec::new(),
        }
    }

    /// The start of `services`, those of `installed` as it declares them, which nothing may
    /// have recorded yet.
    pub(crate) fn of_a_plugin(ctx: &'a Ctx, installed: &Installed, services: &[String]) -> Self {
        let (own, others): (Vec<String>, Vec<String>) = services
            .iter()
            .cloned()
            .partition(|id| installed.services.iter().any(|one| one.service == *id));
        let overlaid = grounded::overlaid(ctx);
        let takes = |id: &String| {
            overlaid.iter().any(|(one, _)| one == id)
                || (installed.services.iter()).any(|one| one.service == *id && one.takes_data)
        };
        let mut over = grounded::mounting(ctx, &others);
        over.extend(own.into_iter().filter(takes));
        Self {
            ctx,
            over,
            ran: Vec::new(),
        }
    }

    /// The same start, with what `before` says ran before it: a start leaves those as they are,
    /// also one that holds the folder that lay where the drive is now.
    pub(crate) fn beside(mut self, before: &Containers) -> Self {
        let ran = |service: &&String| before.ran(service);
        self.ran = self.over.iter().filter(ran).cloned().collect();
        self
    }

    /// Run `command` once.
    ///
    /// # Errors
    ///
    /// Where the data location is not there, before it runs.
    pub(crate) async fn run(self, command: &[String]) -> Result<Launched<Failure>, Box<Problem>> {
        let footing = self.footing().await?;
        let ran = self.ctx.seams.runner.run(command).await;
        let lost = footing.gone(self.ctx, succeeded(&ran)).await;
        Ok(Launched { ran, lost })
    }

    /// Run `command`, and again while a registry refuses an image for its rate limit.
    ///
    /// # Errors
    ///
    /// As [`Self::run`].
    pub(crate) async fn tried(self, command: &[String]) -> Result<Launched<Unrun>, Box<Problem>> {
        let footing = self.footing().await?;
        let ctx = self.ctx;
        let ran = registry::ran(ctx.narrator.as_ref(), &|| ctx.seams.runner.run(command)).await;
        let lost = footing.gone(ctx, succeeded(&ran)).await;
        Ok(Launched { ran, lost })
    }

    /// [`Self::tried`], handing the narrator each line about pulling an image.
    ///
    /// # Errors
    ///
    /// As [`Self::run`].
    pub(crate) async fn told(self, command: &[String]) -> Result<Launched<Unrun>, Box<Problem>> {
        let footing = self.footing().await?;
        let ctx = self.ctx;
        let ran = registry::ran(ctx.narrator.as_ref(), &|| {
            Box::pin(narrated(ctx, command, true))
        })
        .await;
        let lost = footing.gone(ctx, succeeded(&ran)).await;
        Ok(Launched { ran, lost })
    }

    /// Run `command` as it goes, with what it stands on, which is looked at once it ended.
    ///
    /// # Errors
    ///
    /// As [`Self::run`], and where the command cannot be spawned.
    pub(crate) async fn streamed(
        self,
        command: &[String],
    ) -> Result<(Receiver<Progress>, Footing), Box<Problem>> {
        let footing = self.footing().await?;
        let progress =
            (self.ctx.seams.runner.stream(command).await).map_err(|err| Box::new(err.problem()))?;
        Ok((progress, footing))
    }

    async fn footing(&self) -> Result<Footing, Box<Problem>> {
        let root = grounded::location(self.ctx).filter(|_| !self.over.is_empty());
        let Some(root) = root.filter(|_| !self.ctx.dry_run) else {
            return Ok(Footing::default());
        };
        grounded::once(self.ctx).await?;
        Ok(Footing(Some(Held {
            root: root.to_path_buf(),
            point: mounted::found(self.ctx, root).await,
            over: self.over.clone(),
            ran: self.ran.clone(),
        })))
    }
}

fn succeeded<Failing>(ran: &Result<Output, Failing>) -> bool {
    ran.as_ref().is_ok_and(Output::succeeded)
}

impl Footing {
    /// What is said where the drive the start stood on went, once what it started over it is
    /// stopped, or nothing where the drive is there or is back, which has them restarted.
    /// Where the location is mounted is kept where the start `came_up`, which has each that ran
    /// before it and does not see the drive restarted, and where it was mounted before is kept
    /// where that went.
    pub(crate) async fn gone(&self, ctx: &Ctx, came_up: bool) -> Option<Box<Problem>> {
        let Held {
            root,
            point,
            over,
            ran,
        } = self.0.as_ref()?;
        mounted::kept_where_it_went(ctx, root, point.as_deref()).await;
        let volume = ctx.seams.volume.as_ref();
        let looking = grounded::standing(ctx, volume, root);
        let Ok(Standing::Away(why)) = tokio::time::timeout(mounted::WITHIN, looking).await else {
            if came_up {
                mounted::kept(ctx).await;
                let started = Over::services(ctx, root, Some(ran.clone()), START);
                if !ran.is_empty() {
                    started.restart_blind().await;
                }
            }
            return None;
        };
        let started = Over::services(ctx, root, Some(over.clone()), START);
        match started.stop(volume, AGAIN).await {
            Ended::Back(_) => None,
            Ended::Stopped(halt) => Some(Box::new(went(ctx, &why, &halt))),
            Ended::Quiet => Some(Box::new(went(ctx, &why, &Halt::default()))),
        }
    }
}

/// What to tell an operator whose data drive went for `why` while a start over it ran, `halt`
/// being what stopping what it started came to.
fn went(ctx: &Ctx, why: &Problem, halt: &Halt) -> Problem {
    let mut said = vec![format!(
        "The data drive went away while services were starting: {}",
        why.summary
    )];
    said.extend(halt.said());
    let mut again =
        Remedy::new("Connect the drive or mount holding the data location, then start again");
    if ctx.asker.is_nobody() {
        let forms = crate::app::autostart::load(ctx).forms().to_vec();
        again = again.with_detail(over::starts_again(&forms));
    }
    Problem::new(
        NO_DATA_LOCATION,
        said.join(". "),
        "What starts over a drive that is gone writes to this machine's own disk in its place, so \
         what was started over it is stopped again. What it wrote there was left as it is.",
        again,
    )
    .in_state(State::Guided)
}

/// Run `command`, a start or a restart of `addressed` with `before` holding what the engine
/// held before it: what it came to, and what is said where the drive went meanwhile, each part
/// it first started claimed or stopped again by then.
///
/// # Errors
///
/// Where the data location is not there before it runs, where it went and the command could not
/// be run to the end, and what [`first::ran_or_judged`] refuses.
pub(super) async fn judged(
    ctx: &Ctx,
    (command, telling): (&[String], bool),
    (before, addressed): (&Containers, &[String]),
) -> Result<(Output, Option<Box<Problem>>), Box<Problem>> {
    let launch = Launch::of(ctx, addressed).beside(before);
    let Launched { ran, lost } = if telling {
        launch.told(command).await?
    } else {
        launch.tried(command).await?
    };
    let Some(lost) = lost else {
        let output = first::ran_or_judged(ctx, ran, Some((before, addressed))).await?;
        return Ok((output, None));
    };
    let lost = claimed(ctx, lost, before, addressed).await;
    match ran {
        Ok(output) => Ok((output, Some(lost))),
        Err(_) => Err(lost),
    }
}

/// Run `command`, which does `action` to `addressed`, `before` holding what the engine held
/// before it: what it came to, and what is said where it started something over a data drive
/// that went meanwhile.
///
/// # Errors
///
/// As [`judged`] for a start or a restart, and where any other command cannot be run.
pub(super) async fn carried(
    ctx: &Ctx,
    action: &Action,
    command: &[String],
    (before, addressed): (&Containers, &[String]),
) -> Result<(Output, Option<Box<Problem>>), Box<Problem>> {
    if super::keeps_running(action) {
        let telling = (command, super::starts(action));
        return judged(ctx, telling, (before, addressed)).await;
    }
    let ran = registry::ran(ctx.narrator.as_ref(), &|| {
        Box::pin(async move {
            if matches!(action, Action::Pull(_)) {
                narrated(ctx, command, false).await
            } else {
                ctx.seams.runner.run(command).await
            }
        })
    })
    .await;
    let output = first::ran_or_judged(ctx, ran, None).await?;
    Ok((output, None))
}

/// `lost`, saying too what became of each part the start first started: claimed, or stopped
/// again.
pub(super) async fn claimed(
    ctx: &Ctx,
    lost: Box<Problem>,
    before: &Containers,
    addressed: &[String],
) -> Box<Problem> {
    let first = first::started(ctx, before, addressed).await;
    first::carried(lost, &first)
}

#[cfg(test)]
mod tests;
