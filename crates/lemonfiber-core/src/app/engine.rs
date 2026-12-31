//! Running the container engine and reading back what it is doing — bringing the stack
//! up, down and back, streaming its logs, and the status, configuration, diagnostic and
//! version reports a surface renders. The command model and the dispatcher that routes to
//! these live in the parent module; this is the engine work each command carries out.

use std::ops::ControlFlow;

use super::Ctx;
use crate::error::{Diagnose, Problem};
use crate::model::LifecycleReport;
use crate::stack::closure::{everything, resolve, Plan};
use crate::stack::compose::Action;
use beside::{beside_readied, Beside};
pub(crate) use composing::Renewal;
use composing::{compose, Composed};

mod accompanied;
mod admitting;
pub(crate) use admitting::admitted;
pub(crate) use gate::{holds, Chooser};
mod before_start;
mod beside;
mod composing;
mod declared;
pub(crate) use declared::{catalogue, forms, provenance, version};
mod diagnosis;
mod egressed;
mod erasing;
mod estimating;
mod failing;
mod fenced;
mod fetching;
pub(crate) use fetching::{refusal as fetching_refusal, refused as fetching_refused};
pub(crate) mod first;
mod gate;
pub(crate) mod grounded;
pub(crate) mod halted;
mod holding;
mod inflight;
mod installing;
mod invoking;
mod lock;
mod offered;
mod parting;
pub(crate) use offered::{answering, restarted, switched, up, within};
pub(crate) use parting::ran;
mod preview;
pub(crate) use preview::preview;
mod recreated;
mod remote;
mod settling;
mod status;
mod stopping;
pub(crate) use settling::{fell_short_into, settled_into, standing};
pub(crate) mod registry;
mod streaming;
mod switch;
mod underneath;
mod unheld;
mod unmet;
mod waiting;

pub use diagnosis::diagnose;
pub(crate) use diagnosis::{assembled, assembling, examined, Stack};
pub(crate) use erasing::erased;
pub(crate) use fenced::held_back;
pub(crate) use holding::{belonging, declaring, held_among, held_now, returning};
pub(crate) use inflight::drained;
pub use inflight::InFlightReport;
pub(crate) use inflight::{halt, said_interrupting, teardown};
pub use inflight::{in_flight, in_flight_report, Unfinished, Waiting};
#[cfg(test)]
pub(crate) use installing::left_out;
pub use installing::{
    offline, unstarted, InstallOffered, InstallsAgreed, Offline, REFUSALS as INSTALL_REFUSALS,
};
pub(crate) use installing::{plugins as plugins_of, without_waiting};
pub(crate) use invoking::{invocation, invocation_proving, started_alone};
pub use lock::{claimed, released, Claim, LOCKFILE};
pub use recreated::Containers;
pub(crate) use recreated::{came_up_within, every_filler};
pub use streaming::{logs, pull_progress, start_progress, started, LogsReport};
pub(crate) use streaming::{narrated, read as read_logs};
// Reached only by the tests that drive the decision directly rather than through a
// whole run — which is the right level for it, since which checks name a service is a
// separate question from what happens to a finding that does.
#[cfg(test)]
pub(crate) use diagnosis::quoted;
pub(crate) use status::{active, status};
pub(crate) use switch::switch;

/// Whether the machine the engine runs on has what the stack mounts, where the stack
/// mounts it.
///
/// Two machines can be in the way, and each has its own guard: a remote engine's,
/// which may not have the location at all, and the one under a container this copy
/// runs in, which may keep a path somewhere other than where the container sees it.
/// One function for both, because every path that runs Compose has to ask both, and
/// a guard reached through a second call is one some path forgets.
///
/// Reached from outside this module by the one lifecycle path that does not run the
/// prelude the rest share, which is the staged half of an update.
///
/// # Errors
///
/// Returns whichever guard's [`Problem`] refused first.
pub(crate) async fn verified(ctx: &Ctx) -> Result<(), Box<Problem>> {
    remote::verified(ctx).await?;
    underneath::verified(ctx).await
}

/// What every action does just before it runs: a start or a restart refused where a
/// directory the project mounts is reached through a link, then what the action brings
/// back or takes away let go of.
///
/// # Errors
///
/// The refusal of a start or a restart over a directory reached through a link.
pub(crate) fn before(ctx: &Ctx, action: &Action, addressed: &[String]) -> Result<(), Box<Problem>> {
    if matches!(
        action,
        Action::Up | Action::Start(_) | Action::Restart(_) | Action::Once(_)
    ) {
        super::project::unlinked(ctx, addressed)?;
    }
    halted::before(ctx, action, addressed);
    Ok(())
}

/// Whether this action brings services up, whichever way it was addressed.
///
/// Both are a start, and both have to be waited on: "started" that means "a process
/// exists" is a claim the operator will disprove by opening a browser, and that is no
/// less true of one service than of eight.
const fn starts(action: &Action) -> bool {
    matches!(action, Action::Up | Action::Start(_))
}

/// Whether `action` leaves the stack running, which is what moves lemonfiber's own
/// guards onto their plugins.
const fn keeps_running(action: &Action) -> bool {
    matches!(action, Action::Up | Action::Start(_) | Action::Restart(_))
}

/// The services an action is aimed at: the ones it names, or everything its plan holds.
///
/// What a stop is written down against and what a start lets go of, so the two are
/// asked of the same list. Naming none is the whole plan, as it is to Compose.
pub(crate) fn addressed(action: &Action, plan: &Plan) -> Vec<String> {
    named(action).unwrap_or_else(|| plan.services.clone())
}

/// The services `action` names, where it names any.
fn named(action: &Action) -> Option<Vec<String>> {
    match action {
        Action::Start(named)
        | Action::Stop(named)
        | Action::Remove(named)
        | Action::Create(named)
        | Action::Restart(named)
        | Action::Pull(named)
            if !named.is_empty() =>
        {
            Some(named.clone())
        }
        Action::Once(service) => Some(vec![service.clone()]),
        Action::Up
        | Action::Down
        | Action::Start(_)
        | Action::Stop(_)
        | Action::Remove(_)
        | Action::Create(_)
        | Action::Restart(_)
        | Action::Pull(_)
        | Action::Config => None,
    }
}

/// Each guard move the stack `forms` resolve against takes.
async fn guards_moved(
    ctx: &Ctx,
    forms: &[String],
) -> Result<Vec<crate::update::run::Moved>, Box<Problem>> {
    let (manifest, _) = resolved(ctx, forms)?;
    Ok(crate::app::plugins::guarding::taken(ctx, &manifest).await)
}

/// Everything a lifecycle command settles before anything runs: the manifest, the
/// command to spawn, and the report it will be filling in.
///
/// Its own function because a start can be run two ways — waited on, or streamed as
/// it goes — and the two must not be able to disagree about which services a form
/// holds, what would be left out, or whether stopping is even allowed. Running the
/// command is the only part that differs, so it is the only part that is not here.
async fn readied(
    ctx: &Ctx,
    forms: &[String],
    action: &Action,
    leaving_held: bool,
) -> Result<Readied, Box<Problem>> {
    // Asked first, and of every action rather than only of a teardown: a stack
    // brought up against a machine that has not got its location comes up empty, and
    // one stopped there stops something that was never started. Before the stack is
    // materialised rather than after, so a run that is going to be refused does not
    // rewrite anything on the way to saying so.
    verified(ctx).await?;
    let beside = if starts(action) {
        Box::pin(beside_readied(ctx)).await
    } else {
        Beside::default()
    };

    // Before the project is composed, so what it writes already holds each guard moved
    // onto its plugin.
    let guards = if keeps_running(action) {
        guards_moved(ctx, forms).await?
    } else {
        Vec::new()
    };

    let Composed {
        manifest,
        plan,
        command,
        action,
        addressed,
        stack_edits,
        project,
        networking,
        renewal,
        ..
    } = Box::pin(compose(ctx, forms, action, gate::Chooser::of(leaving_held))).await?;
    let action = &action;

    // Asked before anything is run, and only of a teardown. Bringing a form up or
    // restarting part of one takes nothing away from anybody; stopping is the one
    // action whose effect reaches forms the operator did not name.
    if action == &Action::Down {
        stopping::permitted(ctx, &manifest, forms).await?;
    }

    let asking = (&manifest, &project.topology);
    let (port_conflicts, sweep, copies) =
        before_start::binding(ctx, action, asking, &addressed).await;

    let (plan, installing, offer, restarts) = match action {
        Action::Up => Box::pin(installing::offering(ctx, plan)).await,
        _ => (plan, Vec::new(), None, Vec::new()),
    };
    let (moves, waiting) = holding::moved_and_waiting(ctx, action, &manifest).await;
    let (unfenced, unegressed) = holding::held_back_by(action, &project)?;
    let report = LifecycleReport {
        action: action.name().to_owned(),
        plan,
        command: command.clone(),
        rehearsed: ctx.dry_run,
        status: None,
        compose_said: None,
        services: Vec::new(),
        condition: None,
        stack_edits,
        port_conflicts,
        forwarding: None,
        secured: None,
        watched: None,
        switched: None,
        held: None,
        offer,
        unvetted: crate::overlay::unvetted(ctx),
        moves,
        guards,
        installing,
        restarts,
        created_again: before_start::created_again(
            ctx,
            action,
            &addressed,
            &networking.taken(&sweep),
        )
        .await,
        swept: networking.swept_with(&sweep),
        left_over: networking.left_over(&sweep),
        still_going: Vec::new(),
        unsettled: Vec::new(),
        networks_created: networking.created,
        networks_recreated: networking.recreated,
        unwatched: sweep.unwatched(beside.passing.as_deref()),
        passing: beside.passing,
        fencing: beside.fencing,
        unfenced,
        narrowed: None,
        outside_fence: Vec::new(),
        unegressed,
        waiting,
        rendering: beside.rendering,
        unrendered: unrendered(action, &project),
        forwarded: None,
        first: crate::model::FirstStart::default(),
    };
    Ok(Readied {
        manifest,
        command,
        report,
        sweep,
        copies,
        renewal,
        addressed,
        action: action.clone(),
    })
}

/// Each service `action` leaves out of `project` because its picture could not be drawn, where
/// it starts anything.
fn unrendered(action: &Action, project: &crate::project::Project) -> Vec<String> {
    if starts(action) {
        super::project::unrendered(project)
    } else {
        Vec::new()
    }
}

/// What a lifecycle command settled before anything runs.
struct Readied {
    /// The stack's manifest.
    manifest: lemonfiber_manifest::Manifest,
    /// The command to spawn.
    command: Vec<String>,
    /// The report it fills in.
    report: LifecycleReport,
    /// The networks a start takes away before it runs.
    sweep: super::project::Sweep,
    /// The volumes a start copies before it runs.
    copies: super::project::Copies,
    /// What a start takes away before it runs.
    renewal: Renewal,
    /// Each service it runs, stops or takes away.
    addressed: Vec<String>,
    /// The action it settled: the one asked for, less each service a start lemonfiber chose
    /// itself leaves out because the project holds it back.
    action: Action,
}

/// Resolve forms, build the command, and run it unless this is a rehearsal.
///
/// Nothing here decides anything a surface could have decided differently, which
/// is the point: `up` from a keypress and `up` from a subcommand reach this same
/// function with the same arguments.
pub(crate) async fn lifecycle(
    ctx: &Ctx,
    forms: &[String],
    action: &Action,
) -> Result<LifecycleReport, Box<Problem>> {
    answering(ctx, forms, action, None, &[], false).await
}

/// A start lemonfiber chose itself, of `forms` with `action`: where the project holds back a
/// service it names, that service is left out and reported held, and the rest start.
///
/// # Errors
///
/// What [`lifecycle`] returns, but for a held-back service it names.
pub(crate) async fn booted(
    ctx: &Ctx,
    forms: &[String],
    action: &Action,
) -> Result<LifecycleReport, Box<Problem>> {
    answering(ctx, forms, action, None, &[], true).await
}

/// The operation itself, with the stack already claimed for it.
async fn worked(
    ctx: &Ctx,
    forms: &[String],
    action: &Action,
    offer: Option<&str>,
    approved: &[String],
    leaving_held: bool,
) -> Result<LifecycleReport, Box<Problem>> {
    let installed = match before_start::installed(ctx, forms, action, (offer, approved)).await? {
        ControlFlow::Break(unstarted) => return Ok(unstarted),
        ControlFlow::Continue(installed) => installed,
    };
    let Readied {
        manifest,
        command,
        mut report,
        sweep,
        copies,
        renewal,
        addressed,
        action,
    } = readied(ctx, forms, action, leaving_held).await?;
    let action = &action;
    offered::answered(action, (&mut report, &addressed), offer)?;
    report.unsettled = crate::seed::run::left(installed.unsettled, report.guards.iter());
    report.watched = crate::seed::run::lost(installed.watched, report.guards.iter());

    // A rehearsal stops here deliberately: it has already done everything except
    // the one irreversible step, so what it reports is what would run rather
    // than an approximation of it.
    if ctx.dry_run {
        if starts(action) {
            report.fencing = unheld::rehearsed(ctx, forms, action);
        }
        if action == &Action::Up {
            report.watched = crate::seed::run::unwatching(ctx, forms, &[]).await;
        }
        if starts(action) || matches!(action, Action::Restart(_)) {
            report.first = first::rehearsed(ctx, &addressed).await;
        }
        return Ok(report);
    }

    // Nothing is spawned over a data location that is not there. Compose would make
    // the directory rather than refuse, on whatever sits under the mount point, and
    // the stack would then look entirely healthy while filing a second library onto
    // the system disk. The streamed start asks the same thing at the same point.
    grounded::grounded(ctx, action).await?;
    if matches!(action, Action::Restart(_)) {
        grounded::over(ctx, &addressed).await?;
    }
    sweep.taken_away(ctx).await;
    copies.made(ctx).await?;

    if starts(action) {
        crate::screening::door::made_before_start(ctx, &manifest);
        crate::seed::run::encrypting::made_before_start(ctx, &manifest);
        crate::certificate::declared::made_before_start(ctx, &manifest)?;
    }

    // Let go of what is about to start before it runs, and write down what a stop
    // stopped once it has: a start that falls over must read as the failure it is,
    // and a stop the operator asked for must not.
    before(ctx, action, &addressed)?;
    let held = renewal
        .carried_out(ctx)
        .await?
        .installing(&installed.services);
    let restarting = match action {
        Action::Restart(_) => Some(recreated::Containers::read(ctx).await),
        _ => None,
    };
    if restarting.is_some() {
        super::project::created_anew(ctx, &addressed).await?;
    }
    let command = &command;
    let ran = registry::ran(ctx.narrator.as_ref(), &|| {
        Box::pin(async move {
            if matches!(action, Action::Pull(_)) || starts(action) {
                streaming::narrated(ctx, command, starts(action)).await
            } else {
                ctx.seams.runner.run(command).await
            }
        })
    })
    .await;
    let judging = (starts(action) || restarting.is_some())
        .then(|| (restarting.as_ref().unwrap_or(&held), addressed.as_slice()));
    let output = first::ran_or_judged(ctx, ran, judging).await?;
    report.status = output.status;
    report.compose_said = failing::said(ctx, &output);
    halted::after(ctx, action, &addressed).await;
    report.still_going = super::scheduled::still_going(ctx, forms, action, &addressed).await;
    let taken_down = action == &Action::Down && output.succeeded();
    cleared(ctx, &manifest, taken_down).await;

    // What the operator has just asked for, written down before anything is waited
    // on. A start whose services never settle has still started them, and a boot
    // that forgot which form that was would bring back the wrong one.
    report.narrowed = super::autostart::narrowed(ctx, action, forms, &report);
    super::autostart::noted(ctx, action, forms, &report);
    super::scheduled::started(ctx, action, &report);

    // Starting waits for the services to be usable, because "started" that
    // means "a process exists" is a claim the operator will disprove by opening
    // a browser. Nothing else waits: stopping is done when Compose says so. A start
    // that failed is not waited on, and still says where what it addressed stands.
    if starts(action) {
        if output.succeeded() {
            grounded::came_up(ctx).await?;
            settled_into(ctx, &manifest, &mut report, (action, &addressed, &held)).await?;
        } else {
            fell_short_into(ctx, &manifest, &mut report, &addressed).await;
            report.first = first::started(ctx, &held, &addressed).await;
        }
    }
    if let Some(before) = restarting {
        if output.succeeded() {
            super::project::behind::rejoined(ctx, &addressed).await;
        }
        report.first = first::started(ctx, &before, &addressed).await;
    }
    if starts(action) || matches!(action, Action::Restart(_)) {
        report.outside_fence = super::project::outside::left_outside(ctx, &manifest).await;
    }

    Ok(report)
}

/// The stack's manifest, and what the named forms come to in it.
///
/// The prelude of everything that acts on a form. Shared so that a preview, a
/// lifecycle command and a streamed pull resolve the same names the same way
/// and refuse them in the same words — three paths to one answer is three ways
/// for them to differ about which services a form holds.
pub(crate) fn resolved(
    ctx: &Ctx,
    forms: &[String],
) -> Result<(lemonfiber_manifest::Manifest, Plan), Box<Problem>> {
    let manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|err| Box::new(err.problem()))?;
    // Naming no form asks for everything. The one place that choice is made, so
    // every operation that resolves a plan means the same thing by an empty list —
    // and `everything` is every declared profile rather than every form composed
    // together, which forms that refuse each other's company would refuse.
    let mut plan = if forms.is_empty() {
        everything(&manifest, ctx.settings.supported())
    } else {
        resolve(&manifest, forms, ctx.settings.supported())
    }
    .map_err(|err| Box::new(err.problem()))?;
    plan = crate::stack::closure::joined(plan, &manifest, &inflight::joining(ctx));
    let replaced = super::targets::replaced_parts(ctx, &manifest);
    plan.services.retain(|service| !replaced.contains(service));
    let installed = estimating::beside(ctx, &[]);
    let footprint =
        estimating::Running::of(ctx, &manifest, (&installed, &[]), &plan).estimated(ctx);
    plan.footprint = footprint;
    Ok((manifest, plan))
}

/// Take away what a teardown of the stack `manifest` declares leaves, where it was `taken_down`:
/// the containers the project as written does not hold, and its networks.
async fn cleared(ctx: &Ctx, manifest: &lemonfiber_manifest::Manifest, taken_down: bool) {
    let topology = taken_down
        .then(|| super::project::topology(ctx, manifest).ok())
        .flatten();
    if let Some(topology) = topology {
        super::project::unwritten_taken_down(ctx, &topology).await;
        super::project::networks_taken_down(ctx, &topology).await;
    }
}

#[cfg(test)]
mod tests;
