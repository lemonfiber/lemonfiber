//! Running the container engine and reading back what it is doing — bringing the stack
//! up, down and back, streaming its logs, and the status, configuration, diagnostic and
//! version reports a surface renders. The command model and the dispatcher that routes to
//! these live in the parent module; this is the engine work each command carries out.

use super::Ctx;
use crate::error::{Diagnose, Problem};
use crate::model::{LifecycleReport, StackEdit};
use crate::stack::closure::{everything, resolve, Plan};
use crate::stack::compose::Action;
use beside::{beside_readied, Beside};
pub(crate) use composing::Renewal;
use composing::{compose, Composed};

mod beside;
mod composing;
mod declared;
pub(crate) use declared::{catalogue, forms, provenance, version};
mod diagnosis;
mod egressed;
mod fenced;
mod fetching;
mod grounded;
pub(crate) mod halted;
mod inflight;
mod installing;
mod lock;
mod offered;
mod parting;
pub(crate) use offered::{answering, restarted, switched, up};
pub(crate) use parting::ran;
mod preview;
pub(crate) use preview::preview;
mod recreated;
mod remote;
mod settling;
mod status;
mod stopping;
pub(crate) use settling::{fell_short_into, settled_into, standing};
mod streaming;
mod switch;
pub(crate) mod throttled;
mod underneath;
mod waiting;

pub use diagnosis::diagnose;
pub(crate) use diagnosis::{assembled, assembling, examined, Stack};
pub(crate) use fenced::held_back;
pub(crate) use inflight::drained;
pub use inflight::InFlightReport;
pub(crate) use inflight::{halt, teardown};
pub use inflight::{in_flight, in_flight_report, Unfinished, Waiting};
#[cfg(test)]
pub(crate) use installing::left_out;
pub use installing::{
    offline, unstarted, InstallOffered, InstallsAgreed, Offline, REFUSALS as INSTALL_REFUSALS,
};
pub(crate) use installing::{plugins as plugins_of, without_waiting};
pub use lock::{claimed, released, Claim};
pub(crate) use recreated::came_up;
pub use recreated::Containers;
pub(crate) use streaming::read as read_logs;
pub use streaming::{logs, pull_progress, start_progress, started, LogsReport};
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
        super::project::unlinked(ctx)?;
    }
    halted::before(ctx, action, addressed);
    Ok(())
}

/// Start `services` alone over the project as every start writes it, held to what every
/// start is held to before it runs; whether Compose started them.
///
/// # Errors
///
/// What writing the project, or the check before a start, refused.
pub(crate) async fn started_alone(ctx: &Ctx, services: &[String]) -> Result<bool, Box<Problem>> {
    let action = Action::Start(services.to_vec());
    let Composed {
        command, renewal, ..
    } = Box::pin(compose(ctx, &[], &action, false)).await?;
    before(ctx, &action, services)?;
    renewal.carried_out(ctx).await?;
    let started = throttled::ran(ctx.narrator.as_ref(), &|| ctx.seams.runner.run(&command)).await;
    Ok(matches!(started, Ok(output) if output.succeeded()))
}

/// The Compose invocation for `action` over the named forms, and the operator's own
/// edits it left in place while materialising.
///
/// The same prelude every lifecycle command runs, offered to the two callers that
/// need the invocation without the run. An update drives Compose service by service
/// rather than form by form, because it starts each service on its own and waits for
/// that one alone, which is a different wait from the whole-plan one beside it; and a
/// rehearsed watch has to say what it would run at the end of a wait it will never
/// take. Building the invocation a second time would be two accounts of where the
/// stack is and which files were written to get there.
///
/// The services it is aimed at come with it, from the same plan, so a caller that runs
/// it can write down a stop or let go before a start without resolving the forms again.
///
/// # Errors
///
/// Returns the [`Problem`] a surface should render when the stack cannot be read,
/// resolved, or written.
pub(crate) async fn invocation(
    ctx: &Ctx,
    forms: &[String],
    action: &Action,
) -> Result<Invocation, Box<Problem>> {
    let composed = Box::pin(compose(ctx, forms, action, false)).await?;
    Ok(Invocation {
        addressed: addressed(action, &composed.plan),
        command: composed.command,
        stack_edits: composed.stack_edits,
        renewal: composed.renewal,
    })
}

/// A Compose invocation built but not run, with what building it wrote and aimed at.
pub(crate) struct Invocation {
    /// The command to spawn.
    pub command: Vec<String>,
    /// The operator's own edits materialising the stack left in place.
    pub stack_edits: Vec<StackEdit>,
    /// The services the command is aimed at.
    pub addressed: Vec<String>,
    /// What a start takes away before the command runs.
    pub renewal: Renewal,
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
    match action {
        Action::Start(named)
        | Action::Stop(named)
        | Action::Remove(named)
        | Action::Restart(named)
        | Action::Pull(named)
            if !named.is_empty() =>
        {
            named.clone()
        }
        Action::Once(service) => vec![service.clone()],
        Action::Up
        | Action::Down
        | Action::Start(_)
        | Action::Stop(_)
        | Action::Remove(_)
        | Action::Restart(_)
        | Action::Pull(_)
        | Action::Config => plan.services.clone(),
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
/// Each service a start holds back because no fence, and each because no egress, can be
/// written for it, in words naming it and why; nothing for any other action.
///
/// # Errors
///
/// Where a start names one of them, as [`fenced::held_back`] and [`egressed::held_back`]
/// refuse it.
fn held_back_by(
    action: &Action,
    project: &crate::project::Project,
) -> Result<(Vec<String>, Vec<String>), Box<Problem>> {
    if !starts(action) {
        return Ok((Vec::new(), Vec::new()));
    }
    Ok((
        fenced::held_back(action, project)?,
        egressed::held_back(action, project)?,
    ))
}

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
        stack_edits,
        project,
        networking,
        renewal,
        ..
    } = Box::pin(compose(ctx, forms, action, leaving_held)).await?;
    let action = &action;

    // Asked before anything is run, and only of a teardown. Bringing a form up or
    // restarting part of one takes nothing away from anybody; stopping is the one
    // action whose effect reaches forms the operator did not name.
    if action == &Action::Down {
        stopping::permitted(ctx, &manifest, forms).await?;
    }

    // Asked only where something is about to bind. A teardown cannot want a port,
    // and a pre-flight before one would be a question about a machine nobody is
    // about to bind on. A rehearsal asks it too, and that is most of the point: what
    // a start would run into is exactly what a rehearsal is for.
    let (port_conflicts, sweep, copies) = if starts(action) {
        (
            super::preflight::conflicting_ports(ctx, &manifest, &plan.services).await,
            super::project::swept(ctx, &project.topology).await,
            super::project::copies(ctx, &manifest).await,
        )
    } else {
        (
            Vec::new(),
            super::project::Sweep::default(),
            super::project::Copies::default(),
        )
    };

    let (installing, offer) = match action {
        Action::Up => Box::pin(installing::offered(ctx, &plan)).await,
        _ => None,
    }
    .map_or_else(Default::default, |one| (one.installs, one.offer));
    let (unfenced, unegressed) = held_back_by(action, &project)?;
    let report = LifecycleReport {
        action: action.name().to_owned(),
        plan,
        command: command.clone(),
        rehearsed: ctx.dry_run,
        status: None,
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
        moves: if starts(action) {
            crate::app::plugins::moving_in::on_offer(ctx, &manifest).await
        } else {
            Vec::new()
        },
        guards,
        installing,
        swept: networking
            .swept
            .iter()
            .chain(&sweep.networks)
            .cloned()
            .collect(),
        networks_created: networking.created,
        networks_recreated: networking.recreated,
        passing: beside.passing,
        fencing: beside.fencing,
        unfenced,
        unegressed,
        rendering: beside.rendering,
        unrendered: if starts(action) {
            super::project::unrendered(&project)
        } else {
            Vec::new()
        },
        forwarded: None,
    };
    Ok(Readied {
        manifest,
        command,
        report,
        sweep,
        copies,
        renewal,
        action: action.clone(),
    })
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

/// `action` with each service `project` holds back left out of the services a start names,
/// or `action` itself where it names nothing else, since a start naming none is the whole plan.
fn leaving_held(action: &Action, project: &crate::project::Project) -> Action {
    let held = |service: &String| {
        project.unfenced.iter().any(|(one, _)| one == service)
            || project.unegressed.iter().any(|(one, _)| one == service)
    };
    match action {
        Action::Start(services) => {
            let kept: Vec<String> = services.iter().filter(|one| !held(one)).cloned().collect();
            if kept.is_empty() {
                action.clone()
            } else {
                Action::Start(kept)
            }
        }
        other => other.clone(),
    }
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
    if matches!(action, Action::Up) && !ctx.dry_run {
        if let Some(offline) = Box::pin(installing::pending(ctx, forms)).await {
            let Readied { report, .. } =
                Box::pin(readied(&ctx.clone().rehearsing(), forms, action, false)).await?;
            if let Some(offline) =
                Box::pin(installing::answer(ctx, offline, offer, approved)).await?
            {
                return Ok(installing::unstarted(action.name(), report.plan, offline));
            }
        }
    }
    let Readied {
        manifest,
        command,
        mut report,
        sweep,
        copies,
        renewal,
        action,
    } = readied(ctx, forms, action, leaving_held).await?;
    let action = &action;
    offered::answered(action, &mut report, offer)?;

    // A rehearsal stops here deliberately: it has already done everything except
    // the one irreversible step, so what it reports is what would run rather
    // than an approximation of it.
    if ctx.dry_run {
        return Ok(report);
    }

    // Nothing is spawned over a data location that is not there. Compose would make
    // the directory rather than refuse, on whatever sits under the mount point, and
    // the stack would then look entirely healthy while filing a second library onto
    // the system disk. The streamed start asks the same thing at the same point.
    grounded::grounded(ctx, action).await?;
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
    let addressed = addressed(action, &report.plan);
    before(ctx, action, &addressed)?;
    let held = renewal.carried_out(ctx).await?;
    let command = &command;
    let output = throttled::ran(ctx.narrator.as_ref(), &|| {
        Box::pin(async move {
            if matches!(action, Action::Pull(_)) || starts(action) {
                streaming::narrated(ctx, command, starts(action)).await
            } else {
                ctx.seams.runner.run(command).await
            }
        })
    })
    .await
    .map_err(|unrun| Box::new(unrun.problem()))?;
    report.status = output.status;
    halted::after(ctx, action, &addressed).await;
    let down = (action == &Action::Down && output.succeeded())
        .then(|| super::project::topology(ctx, &manifest).ok())
        .flatten();
    if let Some(topology) = down {
        super::project::networks_taken_down(ctx, &topology).await;
    }

    // What the operator has just asked for, written down before anything is waited
    // on. A start whose services never settle has still started them, and a boot
    // that forgot which form that was would bring back the wrong one.
    super::autostart::noted(ctx, action, forms, &report);
    super::scheduled::started(ctx, action, &report);

    // Starting waits for the services to be usable, because "started" that
    // means "a process exists" is a claim the operator will disprove by opening
    // a browser. Nothing else waits: stopping is done when Compose says so. A start
    // that failed is not waited on, and still says where what it addressed stands.
    if starts(action) {
        if output.succeeded() {
            settled_into(ctx, &manifest, &mut report, (&addressed, &held)).await?;
        } else {
            fell_short_into(ctx, &manifest, &mut report).await;
        }
    }

    Ok(report)
}

/// The stack's manifest, and what the named forms come to in it.
///
/// The prelude of everything that acts on a form. Shared so that a preview, a
/// lifecycle command and a streamed pull resolve the same names the same way
/// and refuse them in the same words — three paths to one answer is three ways
/// for them to differ about which services a form holds.
pub(super) fn resolved(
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
    Ok((manifest, plan))
}

#[cfg(test)]
mod tests;
