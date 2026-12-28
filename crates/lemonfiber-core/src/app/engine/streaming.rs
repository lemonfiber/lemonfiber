//! The reads that arrive over time rather than all at once.
//!
//! Logs, a pull and a start produce their output as they go, so none is a value that
//! comes back from a command — they stream, and a caller gets a receiver rather than a
//! report. Kept apart from the engine work beside them because the shape of the answer
//! is different: everything else there runs a thing and then says what happened.
//!
//! A start is the odd one, because it is both: Compose narrates while it works *and*
//! there is a report at the end. So it is two calls rather than one — the stream, then
//! the report — and both settle what they are about through the same [`super::readied`]
//! the waited-on path uses, so a streamed start and a buffered one cannot disagree
//! about which services a form holds.

use tokio::sync::mpsc::Receiver;

use super::recreated::Containers;
use super::{compose, fell_short_into, readied, settled_into, Ctx};
use crate::app::ReadingLogs;
use crate::error::{Diagnose, Problem};
use crate::model::LifecycleReport;
use crate::ports::docker::{LogLine, LogQuery};
use crate::ports::process::{Failure, Output, Progress};
use crate::stack::closure::resolve;
use crate::stack::compose::Action;

/// Stream a project's log lines, tagged by the service that wrote them.
///
/// Streaming has its own entry point rather than an [`Outcome`](crate::app::Outcome), because a log
/// stream is not a value that arrives once. Forcing it into one would mean
/// either buffering output that has no end or giving each surface its own way
/// of reading it, and the second is the drift [`dispatch`] exists to prevent —
/// so there is still exactly one implementation, and all three surfaces call it.
///
/// # Errors
///
/// Returns the [`Problem`] a surface should render when the stack cannot be
/// resolved or the engine cannot be reached.
pub async fn logs(
    ctx: &Ctx,
    forms: &[String],
    services: &[String],
    query: LogQuery,
) -> Result<Receiver<LogLine>, Box<Problem>> {
    let manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|err| Box::new(err.problem()))?;

    // Naming forms and naming services are two ways of saying the same thing,
    // and both narrow: a form is the services its profiles declare.
    let mut wanted: Vec<String> = services.to_vec();
    if !forms.is_empty() {
        let plan = resolve(&manifest, forms, ctx.settings.supported())
            .map_err(|err| Box::new(err.problem()))?;
        let profiles: Vec<String> = plan.profiles.into_iter().collect();
        wanted.extend(
            manifest
                .services
                .iter()
                .filter(|service| profiles.contains(&service.profile))
                .filter(|service| services.is_empty() || services.contains(&service.id))
                .map(|service| service.id.clone()),
        );
        wanted.retain(|id| manifest.services.iter().any(|service| &service.id == id));
    }

    let opened = ctx
        .seams
        .engine
        .logs(&ctx.settings.project, &wanted, query)
        .await
        .map_err(|err| Box::new(err.problem()))?;

    // A live stream is handed straight back: it cannot be sorted against lines that
    // have not arrived, so arrival order is the only order it has.
    if query.follow {
        return Ok(opened);
    }
    Ok(one_timeline(opened).await)
}

/// What reading the logs came to.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
pub struct LogsReport {
    /// How many lines were read.
    pub lines: u64,
}

/// Read the logs `asked` names, saying each line through the narrator as it arrives.
///
/// # Errors
///
/// The [`Problem`] [`logs`] refuses with.
pub(crate) async fn read(ctx: &Ctx, asked: &ReadingLogs) -> Result<LogsReport, Box<Problem>> {
    let query = LogQuery {
        tail: asked.tail,
        follow: asked.follow,
    };
    let mut lines = logs(ctx, &asked.forms, &asked.services, query).await?;
    ctx.narrator.logs_opened().await;
    let mut seen = 0_u64;
    while let Some(line) = lines.recv().await {
        seen += 1;
        ctx.narrator.logged(&line).await;
    }
    Ok(LogsReport { lines: seen })
}

/// The same scrollback, drained and put in the order the containers say it happened.
///
/// Draining first is what makes ordering possible at all — one reader per container
/// means the lines arrive in bursts, and a burst cannot be interleaved with one that
/// has not been read yet. It is bounded work: a scrollback is the tail the caller
/// asked for, times the services they asked about.
///
/// Handed back through a channel rather than as a list so that a caller reads the
/// same way whether it is following or not, and the two paths do not become two
/// shapes of reader.
async fn one_timeline(mut opened: Receiver<LogLine>) -> Receiver<LogLine> {
    let mut lines = Vec::new();
    while let Some(line) = opened.recv().await {
        lines.push(line);
    }
    let ordered = crate::logs::interleaved(lines);

    // Sized for what it already holds, so nothing here can block on a reader that is
    // slow to start.
    let (sender, receiver) = tokio::sync::mpsc::channel(ordered.len().max(1));
    for line in ordered {
        // The receiver is held by this function until it is returned, so the only way
        // a send fails is a bug here rather than anything a caller did.
        drop(sender.send(line).await);
    }
    receiver
}

/// Pull the images the named forms need, streaming Compose's progress as it
/// happens rather than waiting on it in silence.
///
/// Like `logs`, this is a standalone streaming entry point rather than a
/// command that returns an `Outcome`: its value is the progress arriving over
/// time, which a one-shot report cannot carry. It drives the very
/// `docker compose pull` a buffered [`Command::Pull`](crate::app::Command::Pull) runs — same argument vector
/// from [`build`](crate::stack::compose::build) — so the two agree on exactly what is pulled, differing only in
/// whether the output is watched or waited for.
///
/// # Errors
///
/// Returns the [`Problem`] a surface should render when the stack cannot be
/// resolved or Compose cannot be spawned.
pub async fn pull_progress(
    ctx: &Ctx,
    forms: &[String],
) -> Result<Receiver<Progress>, Box<Problem>> {
    let command = Box::pin(compose(
        ctx,
        forms,
        &Action::Pull(Vec::new()),
        super::gate::Chooser::Naming,
    ))
    .await?
    .command;
    ctx.seams
        .runner
        .stream(&command)
        .await
        .map_err(|err| Box::new(err.problem()))
}

/// Start these forms, streaming what Compose says as it says it.
///
/// A start is minutes of silence otherwise. Compose narrates pulling an image,
/// creating a network and starting each container, and a surface that swallowed all
/// of it and printed a summary at the end would be hiding the only evidence there is
/// that anything is happening — on the one command where the operator has most reason
/// to wonder whether it has hung.
///
/// The images come down here too, where a start needs any: Compose pulls what is
/// missing before it starts anything, and that is the part that takes the minutes.
///
/// A start of whole forms answers what it offers to install with `agreed` first, as the
/// waited-on path does, and writes and starts nothing where it answers none.
///
/// Answers the stream with each service's container as it stood before the start ran,
/// which [`started`] is handed to wait for every one created again.
///
/// # Errors
///
/// Returns the [`Problem`] a surface should render when another act holds the stack, the
/// stack cannot be resolved, an install it offers is not answered, moved or does not hold,
/// or the program cannot be spawned.
pub async fn start_progress(
    ctx: &Ctx,
    forms: &[String],
    services: &[String],
    agreed: Option<&super::InstallsAgreed>,
) -> Result<(Receiver<Progress>, Containers), Box<Problem>> {
    let claim = super::claimed(ctx, aimed(services).name()).await?;
    let opened = opened(ctx, &claim, forms, services, agreed).await;
    super::released(claim).await;
    opened
}

/// [`start_progress`], with the stack held until the command runs.
async fn opened(
    ctx: &Ctx,
    claim: &super::Claim,
    forms: &[String],
    services: &[String],
    agreed: Option<&super::InstallsAgreed>,
) -> Result<(Receiver<Progress>, Containers), Box<Problem>> {
    let action = aimed(services);
    let mut installed = Vec::new();
    if matches!(action, Action::Up) && !ctx.dry_run {
        if let Some(offline) = Box::pin(super::installing::pending(ctx, forms)).await {
            Box::pin(readied(
                &ctx.clone().rehearsing(),
                claim,
                forms,
                &action,
                false,
            ))
            .await?;
            let (offer, approved) = super::installing::answering(agreed);
            if offer.is_some() {
                super::unheld::refused(ctx, forms, &action, &offline.coming).await?;
            }
            match Box::pin(super::installing::answer(
                ctx, claim, offline, offer, approved,
            ))
            .await?
            {
                super::installing::Answered::Unanswered(offline) => {
                    return Err(Box::new(super::installing::unanswered(&offline)));
                }
                super::installing::Answered::Installed(one) => installed = one,
            }
        }
    }
    if installed.is_empty() {
        super::unheld::refused(ctx, forms, &action, &[]).await?;
    }
    let super::Readied {
        manifest,
        command,
        sweep,
        copies,
        renewal,
        addressed,
        ..
    } = readied(ctx, claim, forms, &action, false).await?;
    // Refused where the data location is not there, after waiting for it. The
    // waited-on path asks the same thing at the same point, for the reason the
    // minting below is done on both: a start that went one way and not the other
    // would leave the one an operator actually types unguarded.
    super::grounded::grounded(ctx, &action).await?;
    sweep.taken_away(ctx).await;
    copies.made(ctx).await?;
    crate::screening::door::made_before_start(ctx, &manifest);
    crate::seed::run::encrypting::made_before_start(ctx, &manifest);
    crate::certificate::declared::made_before_start(ctx, &manifest)?;
    // Let go of what this start addresses, as the waited-on path does: a service that
    // falls over on the way up fell over, whoever stopped it last.
    super::before(ctx, &action, &addressed)?;
    let held = renewal.carried_out(ctx).await?.installing(&installed);
    let progress = ctx
        .seams
        .runner
        .stream(&command)
        .await
        .map_err(|err| Box::new(err.problem()))?;
    Ok((progress, held))
}

/// What a start came to, once its command has run and its services have settled.
///
/// The other half of [`start_progress`]: the stream says what happened as it happened,
/// and this says what it amounts to. Resolving a second time costs nothing — it reads
/// the manifest and no further — and it keeps the report identical to the one the
/// waited-on path builds rather than a second assembly of the same fields.
///
/// Waits for the services to become usable, because "started" that means "a process
/// exists" is a claim the operator will disprove by opening a browser, and then for each
/// whose container is another than `before` held to answer.
///
/// # Errors
///
/// Returns the [`Problem`] a surface should render when another act holds the stack, the
/// stack cannot be resolved or the engine cannot be reached while waiting.
pub async fn started(
    ctx: &Ctx,
    forms: &[String],
    services: &[String],
    (status, before): (Option<i32>, &Containers),
) -> Result<LifecycleReport, Box<Problem>> {
    let claim = super::claimed(ctx, aimed(services).name()).await?;
    let settled = settled(ctx, &claim, forms, services, (status, before)).await;
    super::released(claim).await;
    settled
}

/// [`started`], with the stack held.
async fn settled(
    ctx: &Ctx,
    claim: &super::Claim,
    forms: &[String],
    services: &[String],
    (status, before): (Option<i32>, &Containers),
) -> Result<LifecycleReport, Box<Problem>> {
    let action = aimed(services);
    let super::Readied {
        manifest,
        mut report,
        addressed,
        ..
    } = readied(ctx, claim, forms, &action, false).await?;
    report.status = status;
    // The waited-on path writes the same record at the same point. A start that went
    // one way and not the other would leave the next boot bringing back whatever the
    // last start through the *other* path named, which is worse than nothing.
    super::super::autostart::noted(ctx, &action, forms, &report);
    super::super::scheduled::started(ctx, &action, &report);
    if status == Some(0) {
        settled_into(ctx, &manifest, &mut report, (&addressed, before)).await?;
    } else {
        fell_short_into(ctx, &manifest, &mut report).await;
        report.first = super::first::started(ctx, before, &addressed).await;
    }
    report.outside_fence = super::super::project::outside::left_outside(ctx, &manifest).await;
    Ok(report)
}

/// What a start is aimed at: the named services, or everything the plan holds.
///
/// Naming none is not a narrower request that happens to be empty — it is the whole
/// plan, which is a different Compose invocation rather than the same one with no
/// arguments.
fn aimed(services: &[String]) -> Action {
    if services.is_empty() {
        Action::Up
    } else {
        Action::Start(services.to_vec())
    }
}

/// What Compose writes while it pulls an image, in every line of a start that is about
/// pulling and in none that is about a container, a network or a volume.
const PULLING: [&str; 9] = [
    "Pulling",
    "Pulled",
    "Waiting",
    "Downloading",
    "Download complete",
    "Verifying Checksum",
    "Extracting",
    "Pull complete",
    "Already exists",
];

/// Whether `line` is one Compose writes about pulling an image.
fn pulls(line: &str) -> bool {
    PULLING.iter().any(|word| line.contains(word))
}

/// Run `command`, handing the narrator each line the engine writes while pulling as it
/// arrives: every line of a pull, and of a start those [`PULLING`] names. The lines it keeps
/// are every one that is not about pulling, so what a command that fails said last is known,
/// and those [`super::registry::decides`] reads to decide whether the command runs again.
pub(crate) async fn narrated(
    ctx: &Ctx,
    command: &[String],
    starting: bool,
) -> Result<Output, Failure> {
    let mut progress = ctx.seams.runner.stream(command).await?;
    let mut output = Output {
        status: None,
        stdout: String::new(),
        stderr: String::new(),
    };
    while let Some(event) = progress.recv().await {
        if let Progress::Line(line) = &event {
            if super::registry::decides(line) || !pulls(line) {
                output.stderr.push_str(line);
                output.stderr.push('\n');
            }
        }
        match event {
            Progress::Line(line) if !starting || pulls(&line) => {
                ctx.narrator.pulled(&line).await;
            }
            Progress::Line(_) => {}
            Progress::Ended(status) => output.status = status,
        }
    }
    Ok(output)
}
