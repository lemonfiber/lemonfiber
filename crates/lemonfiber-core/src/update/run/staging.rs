//! Taking the steps an update proposed, one service at a time.
//!
//! The order is the safety. What is still coming down is asked about before anything
//! stops, the disk is measured before anything is pulled, the backup is taken while
//! nothing can be writing to a database, and each service is proven to answer before
//! the next one is touched. A failure at any of them stops the run where it is: a
//! single service that would not come back is diagnosable, and twelve simultaneously
//! are not.
//!
//! The whole stack comes down for the capture, because a capture is refused while
//! anything might be writing to a database — so a run that reaches the end brings it
//! back up, and one that halted leaves it where it stopped for the operator to decide
//! about with the report in front of them. The new images are fetched before it comes
//! down, so the time it is down is the capture and the starts rather than the downloads
//! as well.
//!
//! Services are moved in the order the manifest declares them rather than in the
//! order they read, because that order is where its dependencies are written down —
//! and starting a service before the one it needs is a failure this would then
//! attribute to the wrong image.

use lemonfiber_manifest::Manifest;

use crate::docker::survey_beside;
use crate::error::{Diagnose, Problem};
use crate::instant::Instant;
use crate::journal::{Change as Journalled, Kind};
use crate::stack::compose::Action;
use crate::update::{self, Applied, Change, Ending, Reversal};

use crate::app::{engine, Ctx};

use super::{named, resting, still_transferring, stopping, Report, Underway};
use crate::space::run as space;

/// The operation a stack update is recorded under.
///
/// One word for the whole run rather than one per service, because that is what the
/// operator did and what putting it back would mean: the services were moved as one
/// step and they come back as one, which is also how a run is found again in the
/// history.
pub(crate) const OPERATION: &str = "update";

/// How often a started service is asked whether it is answering yet.
const POLL: std::time::Duration = std::time::Duration::from_millis(500);

/// Take the steps, behind the backup, and say what each of them came to: the backup alone
/// where there is no step to take and `bringing` says a plugin is updated after it.
pub(super) async fn apply(
    ctx: &Ctx,
    manifest: &Manifest,
    (changes, bringing): (Vec<Change>, bool),
    underway: Underway,
) -> Result<Report, Box<Problem>> {
    // First, and of the confirmed run alone: this is the one lifecycle path that does
    // not go through the prelude every other one shares, and it moves services on the
    // machine a remote context names like any other. A stack put back onto a host
    // that has not got the location mounts an empty directory under services that had
    // real ones a moment earlier, which is worse than the case this guard was written
    // for rather than outside it.
    engine::verified(ctx).await?;

    let (held, taking) = taken(ctx, manifest, &changes);
    if taking.is_empty() && !bringing {
        return Ok(Report {
            held,
            ..Report::proposed(changes, engine::InFlightReport::default(), true)
        });
    }
    // Built while nothing has been touched, so a stack that cannot be resolved or
    // written stops the run before the first service is stopped rather than after a
    // backup has been taken and half of them have moved.
    let taking = steps(ctx, taking).await?;

    // Asked before anything stops, because stopping is what would interrupt them.
    let read = engine::in_flight(ctx, &[], &[]).await;
    let (waited, interrupted) = match underway {
        _ if read.quiet() => (read, engine::InFlightReport::default()),
        Underway::Unsaid => return Err(Box::new(still_transferring(&read))),
        Underway::Finishes => {
            let ways = engine::Ways {
                wait: Some(super::WAIT),
                ahead: Some(super::INTERRUPT),
            };
            engine::drained(ctx, engine::Clients::EVERY, &ways).await?;
            (read, engine::InFlightReport::default())
        }
        Underway::Interrupted => (engine::InFlightReport::default(), read),
    };

    // Before anything is pulled rather than after: a fetch that runs out of disk
    // part-way reads as the update being broken rather than as the disk being full.
    space::admits(ctx).await?;
    let pulled_into = space::pulled_into(ctx).await?;

    // Recorded under the same word the history records it under, because a run that
    // has to wait behind this one is told that word and an update is not any of the
    // Compose verbs it issues along the way.
    let claim = engine::claimed(ctx, OPERATION).await?;
    let run = moved(ctx, &claim, manifest, &taking).await;
    engine::released(claim).await;
    let Ran {
        backup,
        edits,
        applied,
        halted,
        first,
        stayed_down,
        interrupts,
        unsettled,
    } = run?;

    // Recorded before the report is built, so a run that is reported is a run that is
    // in the record. Until this, the largest change this product makes to a machine
    // was the one it wrote nothing about: the history could not show that a service
    // had moved, and nothing could be asked about it afterwards.
    if let Some(paths) = crate::app::targets::layout(ctx) {
        crate::app::recover::journalled(
            &paths.journal(),
            &recorded(&applied, &backup, ctx.stamp()),
        )
        .map_err(|failure| Box::new(crate::app::recover::unrecorded("The update", &failure)))?;
    }

    Ok(Report {
        rehearsed: false,
        state: update::state(&changes, &applied),
        changes,
        in_flight: named(&waited.downloads),
        in_flight_unread: waited.unread,
        interrupted: named(&interrupted.downloads),
        interrupted_unread: interrupted.unread,
        interrupts,
        proxy: None,
        backs_up: true,
        confirmed: true,
        backup: Some(backup),
        stack_edits: edits,
        applied,
        halted,
        held,
        stayed_down,
        left_stopped: Vec::new(),
        changelog: super::brought(),
        offer: String::new(),
        unvetted: None,
        moves: Vec::new(),
        moved: Vec::new(),
        guards: Vec::new(),
        unsettled,
        watched: None,
        carried_over: crate::model::CarriedOver::default(),
        pulled_into: Some(pulled_into),
        first,
    })
}

/// One entry per service this run actually moved.
///
/// A service is recorded where it ran on the new version — which is exactly where the
/// run changed something that outlives it. One whose image never arrived, and one the
/// run halted before reaching, are standing on the version they started the day on:
/// writing an entry for either would put a change in the history that nobody made and
/// offer a reversal of it.
///
/// That question is [`Ending::reversal`]'s already, and it is asked of it rather than
/// of the endings by name. The two readings would otherwise be free to drift, and the
/// one that decides what a report offers is the one that must decide what is written
/// down.
fn recorded(applied: &[Applied], backup: &str, at: Instant) -> Vec<Journalled> {
    applied
        .iter()
        .filter(|one| one.reversal == Reversal::Restore)
        .map(|one| Journalled {
            at,
            operation: OPERATION.to_owned(),
            target: one.service.clone(),
            kind: Kind::Pinned {
                previous: one.from.clone(),
                current: one.to.clone(),
                backup: Some(backup.to_owned()),
            },
        })
        .collect()
}

/// Whether a confirmed run over `changes` stops the stack for its backup: there is a step it
/// takes, or it is `bringing` a plugin along.
pub(super) fn stops(ctx: &Ctx, manifest: &Manifest, changes: &[Change], bringing: bool) -> bool {
    bringing || !taken(ctx, manifest, changes).1.is_empty()
}

/// Each service one of `changes` moves that the stack holds back, which no run takes, and
/// every change a run takes.
fn taken(ctx: &Ctx, manifest: &Manifest, changes: &[Change]) -> (Vec<String>, Vec<Change>) {
    held_apart(ordered(manifest, changes), engine::held_now(ctx, manifest))
}

/// The changes worth taking, in the order the manifest declares their services.
///
/// A step lemonfiber refuses is left out rather than attempted: the database has
/// already been through a later version, and the older binary opening it is what
/// would damage it. It stays in the report, so the refusal is visible rather than a
/// service that quietly did not move.
fn ordered(manifest: &Manifest, changes: &[Change]) -> Vec<Change> {
    manifest
        .services
        .iter()
        .filter_map(|service| {
            changes
                .iter()
                .find(|change| !change.refused && change.service == service.id)
        })
        .cloned()
        .collect()
}

/// One service to move, and the invocation that moves it.
///
/// Carried together because they are decided at different moments and used at the
/// same one: what would change is worked out before anything is agreed to, and how
/// Compose is told to start it is the stack as it stands on disk right now.
struct Step {
    /// The step being taken.
    change: Change,
    /// The Compose invocation that starts that one service.
    argv: Vec<String>,
    /// What its start takes away before it runs.
    renewal: engine::Renewal,
}

/// Each change with the invocation that takes it, or why none could be built.
///
/// # Errors
///
/// Returns the [`Problem`] for a stack that cannot be resolved or written.
async fn steps(ctx: &Ctx, taking: Vec<Change>) -> Result<Vec<Step>, Box<Problem>> {
    let mut steps = Vec::with_capacity(taking.len());
    for change in taking {
        let started = Action::Start(vec![change.service.clone()]);
        let invocation = engine::invocation(ctx, &[], &started).await?;
        steps.push(Step {
            change,
            argv: invocation.command,
            renewal: invocation.renewal,
        });
    }
    Ok(steps)
}

/// Each service of `taking` that `held` says the stack holds back, and every change to
/// one it does not, in order.
fn held_apart(taking: Vec<Change>, held: impl Fn(&str) -> bool) -> (Vec<String>, Vec<Change>) {
    let (kept, taken): (Vec<Change>, Vec<Change>) = taking
        .into_iter()
        .partition(|change| held(change.service.as_str()));
    (
        kept.into_iter().map(|change| change.service).collect(),
        taken,
    )
}

/// What stopping, capturing and moving came to.
struct Ran {
    /// Where the backup was written.
    backup: String,
    /// The operator's own edits the stop left in place.
    edits: Vec<crate::model::StackEdit>,
    /// What became of each service the run reached.
    applied: Vec<Applied>,
    /// Why the stack is not as the run found it, where it is not.
    halted: Option<String>,
    /// What first starting what came back came to.
    first: crate::model::FirstStart,
    /// Each service the run stopped that is held back from every start, and why.
    stayed_down: Vec<crate::model::Unran>,
    /// Each service the run stopped for the backup.
    interrupts: Vec<String>,
    /// Each container the stack does not hold that the run stopped for the backup and could
    /// not start again.
    unsettled: Vec<crate::model::Unsettled>,
}

/// Stop, capture, and move — the three that must happen in that order — then start again
/// by name each service that ran, since a start naming none starts every one the stack
/// declares.
async fn moved(
    ctx: &Ctx,
    claim: &engine::Claim,
    manifest: &Manifest,
    taking: &[Step],
) -> Result<Ran, Box<Problem>> {
    fetched(ctx, taking).await;
    let _rested = crate::app::scheduled::rested(ctx, claim, OPERATION, None).await?;
    let before = engine::Containers::read(ctx).await;
    let interrupts = stopping::every(&before);
    let edits = whole(ctx, &Action::Stop(Vec::new())).await?;
    // The safety net, and a precondition rather than an offer: a capture that will
    // not write is a refusal here, so nothing opens its state on a newer binary
    // without something to go back to.
    let (archive, unsettled) = resting::captured(ctx, claim, manifest, &before.living()).await?;
    let (applied, halted) = staged(ctx, manifest, taking).await;
    // Everything the capture took down and this run did not move is still down, so a
    // run that got to the end puts the stack back. One that halted does not: starting
    // the rest after meeting a service that would not come back is the wholesale move
    // taking them one at a time exists to avoid, and what to do next is the
    // operator's, who has the report in front of them.
    //
    // A start that will not run is reported rather than raised. By here every step
    // the run meant to take has been taken and each service answered its own probe,
    // so the update is done and there is nothing to undo — and an error in place of
    // the report is what would have somebody reverse a migration that worked.
    let mut addressed: Vec<String> = taking
        .iter()
        .map(|step| step.change.service.clone())
        .collect();
    let returning = engine::returning(ctx, manifest, interrupts.iter().cloned());
    let halted = if halted.is_some() || returning.is_empty() {
        halted
    } else {
        let restored = whole(ctx, &Action::Start(returning)).await;
        addressed.extend(engine::Containers::read(ctx).await.living());
        restored.err().map(|cause| unrestored(&cause))
    };
    // Whatever came back up that was not running before the update, or that a start of
    // the run addressed, and that the stack holds back or owes a proof is first-started,
    // as any start's is: claimed, or stopped again and said.
    let first = engine::first::started(ctx, &before, &addressed).await;
    let living = engine::Containers::read(ctx).await.living();
    let stopped = before
        .living()
        .into_iter()
        .filter(|service| !living.contains(service));
    Ok(Ran {
        backup: archive.path.display().to_string(),
        edits,
        applied,
        halted,
        first,
        stayed_down: engine::held_among(ctx, manifest, stopped),
        interrupts,
        unsettled,
    })
}

/// Fetch the image each step moves onto, while the stack is still running.
///
/// Best effort, and nothing is reported from it: a fetch that did not land leaves the
/// start that follows to fetch for itself, which reports what it could not fetch the
/// way it always has. A machine where fetching is switched off fetches nothing here,
/// and its starts are told never to. Nothing is fetched for a run with no step to take,
/// since a fetch that names no service is one of every service.
async fn fetched(ctx: &Ctx, taking: &[Step]) {
    let Some(_) = taking.first() else { return };
    let services = taking
        .iter()
        .map(|step| step.change.service.clone())
        .collect();
    if let Ok(invocation) = engine::invocation(ctx, &[], &Action::Pull(services)).await {
        let _ = ctx.seams.runner.run(&invocation.command).await;
    }
}

/// Run one Compose action, over the whole stack where it names no service, and the operator's own edits it left
/// in place while materialising.
///
/// The exit status is not read. What the stop has to establish is that nothing is
/// writing, which the capture asks the engine rather than a process — so a stop that
/// did not work surfaces as the refusal to capture a live database rather than as a
/// second opinion about the same thing. What the start afterwards has to establish
/// was established service by service for everything this run moved, and the rest is
/// on the versions it was already running.
pub(super) async fn whole(
    ctx: &Ctx,
    action: &Action,
) -> Result<Vec<crate::model::StackEdit>, Box<Problem>> {
    let invocation = engine::invocation(ctx, &[], action).await?;
    engine::before(ctx, action, &invocation.addressed)?;
    invocation.renewal.carried_out(ctx).await?;
    ctx.seams
        .runner
        .run(&ctx.carrying.without(&invocation.command))
        .await
        .map_err(|err| Box::new(err.problem()))?;
    engine::halted::after(ctx, action, &invocation.addressed).await;
    Ok(invocation.stack_edits)
}

/// Why a run that met a service which would not come back stopped there, and where
/// that leaves the stack.
///
/// Where it leaves the stack is said because it is not where the operator left it:
/// everything came down for the capture and only what moved is back up, which is a
/// fact somebody reading a halted run has no other way to learn.
fn halt(change: &Change) -> String {
    format!(
        "{} did not come back on {}, so the run stopped there and nothing after it was touched. \
         Everything came down for the backup and only what moved is up again — lemonfiber up \
         brings the rest of the stack back",
        change.service, change.target
    )
}

/// Why a run that took every step it meant to has left the stack down anyway.
///
/// Said in the report rather than raised as a problem, because the update is not what
/// failed: every service that was going to move moved, and each answered its own probe
/// before the next was touched. What did not happen is the stack coming back after the
/// capture — a second fact about the same run, and the only one left to act on.
fn unrestored(cause: &Problem) -> String {
    format!(
        "The stack would not start again afterwards: {}. Everything came down for the backup \
         and only what moved is up again — lemonfiber up brings the rest of the stack back. \
         The update itself is done: every service above moved and answered its own probe, so \
         there is nothing here to roll back",
        cause.summary
    )
}

/// What became of each service the run reached, and why it stopped where it did.
async fn staged(ctx: &Ctx, manifest: &Manifest, taking: &[Step]) -> (Vec<Applied>, Option<String>) {
    let mut applied = Vec::new();
    let mut halted = None;
    let mut left = taking.iter();
    for step in left.by_ref() {
        let (ending, detail) = one(ctx, manifest, step).await;
        applied.push(Applied::ended(&step.change, ending, detail));
        if !matches!(ending, Ending::Updated | Ending::LeftAsItWas) {
            halted = Some(halt(&step.change));
            break;
        }
    }
    // Everything the run never got to, said rather than left out. A service missing
    // from the list would read as one that was already where it should be.
    for step in left {
        applied.push(Applied::ended(&step.change, Ending::NotReached, None));
    }
    (applied, halted)
}

/// Let go of what a start of `service` addresses, and take away first each container
/// `step`'s start creates again.
///
/// # Errors
///
/// Where what the start addresses could not be let go of, or a container it creates again
/// could not be taken away.
async fn readied(ctx: &Ctx, step: &Step, service: &[String]) -> Result<(), Box<Problem>> {
    engine::before(ctx, &Action::Start(service.to_vec()), service)?;
    step.renewal.carried_out(ctx).await.map(drop)
}

/// Move one service onto its pin, and find out whether it came back: one whose container could
/// not go yet is started as it was, which halts nothing.
async fn one(ctx: &Ctx, manifest: &Manifest, step: &Step) -> (Ending, Option<String>) {
    let service = std::slice::from_ref(&step.change.service);
    let before = ctx.carrying.left().len();
    if let Err(refused) = readied(ctx, step, service).await {
        return (Ending::NotFetched, Some(refused.summary));
    }
    let mut since = ctx.carrying.left().into_iter().skip(before);
    let left = since
        .find(|one| one.service == step.change.service)
        .map(|one| one.said());
    match ctx
        .seams
        .runner
        .run(&ctx.carrying.without(&step.argv))
        .await
    {
        Err(failure) => (Ending::NotFetched, Some(failure.to_string())),
        Ok(output) if !output.succeeded() => (Ending::NotFetched, Some(refusal(&output))),
        Ok(_) if left.is_some() => (Ending::LeftAsItWas, left),
        Ok(_) => answering(ctx, manifest, &step.change.service).await,
    }
}

/// What Compose said when it would not bring a service up.
///
/// Its own words, whichever stream they arrived on: a pull that could not reach the
/// registry writes to one and a compose file it will not accept writes to the other,
/// and an operator needs whichever of them there is.
fn refusal(output: &crate::ports::process::Output) -> String {
    let said = output.stderr.trim();
    if said.is_empty() {
        return output.stdout.trim().to_owned();
    }
    said.to_owned()
}

/// Wait for one service to be answering on its new image, or say why it is not.
///
/// One service rather than the whole plan, which is what makes this a staged update
/// at all: the rest of the stack is deliberately still down, and a wait that counted
/// it would time out on the services this run has not reached yet.
async fn answering(ctx: &Ctx, manifest: &Manifest, service: &str) -> (Ending, Option<String>) {
    let profiles: Vec<String> = manifest
        .services
        .iter()
        .filter(|one| one.id == service)
        .map(|one| one.profile.clone())
        .collect();
    let deadline = ctx.seams.clock.now() + ctx.patience;
    let beside = crate::app::plugins::read_beside(ctx, manifest);
    loop {
        let Ok(containers) = ctx.seams.engine.list(&ctx.settings.project).await else {
            return (
                Ending::NotStarted,
                Some("the container engine stopped answering".to_owned()),
            );
        };
        let seen = survey_beside(
            manifest,
            &beside,
            &profiles,
            &containers,
            &engine::halted::load(ctx),
            ctx.settings.supported(),
        );
        let state = seen
            .iter()
            .find(|one| one.id == service)
            .map(|one| one.state);
        match state {
            Some(state) if state.settled() && !state.wants_attention() => {
                return (Ending::Updated, None)
            }
            Some(state) if state.settled() => {
                return (
                    Ending::NotStarted,
                    Some("it started on the new image and is not working".to_owned()),
                )
            }
            _ => {}
        }
        if ctx.seams.clock.now() >= deadline {
            return (
                Ending::NotStarted,
                Some("it did not finish starting".to_owned()),
            );
        }
        tokio::time::sleep(POLL).await;
    }
}

#[cfg(test)]
mod tests;
