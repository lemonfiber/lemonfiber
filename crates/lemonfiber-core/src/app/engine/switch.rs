//! Making named forms the active set, moving as little as possible.
//!
//! Narrowing is not stopping and starting again. A service the old shape of the
//! stack and the new one both hold keeps running, because restarting it would
//! interrupt work the operator did not ask to interrupt — a download in flight, a
//! library scan half done. So the new closure is resolved, what is up is surveyed,
//! and only the difference in each direction is acted on.
//!
//! Deciding *what* moves is pure and lives here as [`moved`]; running the two
//! Compose invocations that carry it out is the rest.

use lemonfiber_manifest::Manifest;

use super::gate::Chooser;
use super::{compose, halted, lock, settled_into, Composed};
use crate::app::Ctx;
use crate::docker::{stopping_order, survey_beside, Service, State};
use crate::error::{Diagnose, Problem};
use crate::model::{LifecycleReport, SwitchHalf, Switched};
use crate::stack::closure::Plan;
use crate::stack::compose::{build, Action};

mod halfway;

/// What this reports itself as having done.
///
/// Not a Compose subcommand, unlike every other lifecycle action: a switch is up to
/// two of them, and naming it after either would describe half of what happened.
const SWITCH: &str = "switch";

/// Make the named forms the active set, stopping only what falls outside them.
///
/// Stopping happens first. What is stopped is by definition outside the new
/// closure, and freeing its ports and its network namespace before the new set
/// starts is what keeps a switch from failing on an address the old shape still
/// held. A stop that fails stops the switch: starting the new set over one that
/// would not go down is how two shapes of the stack come to be running at once.
///
/// A rehearsal still surveys — reading what is running is not acting on it — and
/// then reports both invocations without running either, because what an operator
/// wants from a rehearsed switch is precisely the list of what it would stop. That
/// makes this the one lifecycle command whose rehearsal needs a reachable engine,
/// and it is the right trade: what a switch would move is a statement about what is
/// running, and an engine that cannot be asked leaves it nothing to say. Refusing
/// beats reporting that nothing would stop, which would be a claim about a stack it
/// never managed to look at.
///
/// # Errors
///
/// Returns the [`Problem`] a surface should render when the stack cannot be read,
/// the forms cannot be resolved, the engine cannot be reached, or the services that
/// were started never became usable.
pub(crate) async fn switch(
    ctx: &Ctx,
    forms: &[String],
    agreed: Option<&super::InstallsAgreed>,
) -> Result<LifecycleReport, Box<Problem>> {
    // Claimed for the same reason `lifecycle` claims: a switch stops services and
    // starts others, and two of them against one stack interleave a teardown with a
    // start. Given back whether it worked or not — an early return between the two
    // would leave the stack claimed by a run that has already finished.
    //
    // Recorded under its own name rather than under either of the two Compose
    // invocations it runs, because a run waiting behind it is shown that word and
    // "down" would be half of what is in the way.
    let claim = lock::claimed(ctx, SWITCH).await?;
    let outcome = answered(ctx, forms, agreed).await;
    lock::released(claim).await;
    outcome
}

/// The switch, once what it offers to install is answered: nothing of the forms written,
/// stopped or started where it offers an install nobody answered.
async fn answered(
    ctx: &Ctx,
    forms: &[String],
    agreed: Option<&super::InstallsAgreed>,
) -> Result<LifecycleReport, Box<Problem>> {
    let mut installed = super::installing::Brought::default();
    if !ctx.dry_run {
        super::remote::rooted(ctx).await?;
        if let Some(offline) = Box::pin(super::installing::pending(ctx, forms)).await {
            let rehearsed = Box::pin(moving(&ctx.clone().rehearsing(), forms, &[])).await?;
            let (offer, approved) = super::installing::answering(agreed);
            if offer.is_some() {
                super::unheld::refused(ctx, forms, &Action::Up, &offline.coming).await?;
            }
            match Box::pin(super::installing::answer(ctx, offline, offer, approved)).await? {
                super::installing::Answered::Unanswered(offline) => {
                    let plan = super::estimating::counting(ctx, rehearsed.plan, &offline.coming);
                    return Ok(LifecycleReport {
                        watched: rehearsed.watched,
                        ..super::installing::unstarted(SWITCH, plan, offline)
                    });
                }
                super::installing::Answered::Installed(brought) => installed = brought,
            }
        }
    }
    if !ctx.dry_run && installed.services.is_empty() {
        super::unheld::refused(ctx, forms, &Action::Up, &[]).await?;
    }
    let mut report = Box::pin(moving(ctx, forms, &installed.services)).await?;
    report.unsettled = crate::seed::run::left(installed.unsettled, report.guards.iter());
    if !ctx.dry_run {
        let earlier = crate::seed::run::lost(installed.watched, report.guards.iter());
        report.watched = crate::seed::run::joined(earlier, report.watched.take());
    }
    if ctx.dry_run {
        report.fencing = super::unheld::rehearsed(ctx, forms, &Action::Up);
        let plan = report.plan.clone();
        (
            report.plan,
            report.installing,
            report.offer,
            report.restarts,
        ) = Box::pin(super::installing::offering(ctx, plan)).await;
    }
    Ok(report)
}

/// What runs of every profile the stack declares rather than of the new closure: the
/// services a switch has to stop are the ones the new closure does not hold.
async fn standing(ctx: &Ctx, manifest: &Manifest) -> Result<Vec<Service>, Box<Problem>> {
    let containers = ctx
        .seams
        .engine
        .list(&ctx.settings.project)
        .await
        .map_err(|err| Box::new(err.problem()))?;
    let beside = crate::plugin::Beside {
        services: crate::plugin::every(crate::app::plugins::read_or_empty(ctx).installed()),
        ..crate::app::plugins::read_beside(ctx, manifest)
    };
    let profiles: Vec<String> = manifest
        .profile_ids::<Vec<String>>()
        .into_iter()
        .chain(beside.services.iter().map(|one| one.profile.clone()))
        .collect();
    Ok(survey_beside(
        manifest,
        &beside,
        &profiles,
        &containers,
        &halted::load(ctx),
        ctx.settings.supported(),
    ))
}

/// Run `stopping`, which stops each service of `leaving_behind`, and keep in `report` what it
/// came to: whether it went through.
async fn stopped(
    ctx: &Ctx,
    stopping: &[String],
    leaving_behind: &[String],
    report: &mut LifecycleReport,
) -> Result<bool, Box<Problem>> {
    let output = ctx
        .seams
        .runner
        .run(stopping)
        .await
        .map_err(|err| Box::new(err.problem()))?;
    report.status = output.status;
    report.compose_said = super::failing::said(ctx, &output);
    let stopped = Action::Stop(leaving_behind.to_vec());
    halted::after(ctx, &stopped, leaving_behind).await;
    report.still_going =
        crate::app::scheduled::still_going(ctx, &[], &stopped, leaving_behind).await;
    Ok(output.succeeded())
}

/// The switch itself, with the stack already claimed for it, none of the services it just
/// `installed` judged again by its start.
async fn moving(
    ctx: &Ctx,
    forms: &[String],
    installed: &[String],
) -> Result<LifecycleReport, Box<Problem>> {
    // A switch is two lifecycle commands in a coat, so it owes the same pre-flight
    // they do. It does not go through the one they share, which is exactly how a
    // guard comes to hold everywhere but the path nobody remembered.
    super::verified(ctx).await?;
    let beside = Box::pin(super::beside_readied(ctx)).await;
    let guards = super::guards_moved(ctx, forms).await?;

    let Composed {
        manifest,
        plan,
        command,
        addressed,
        stack,
        stack_edits,
        project,
        networking,
        renewal,
        ..
    } = Box::pin(compose(ctx, forms, &Action::Up, Chooser::Naming)).await?;

    let running = standing(ctx, &manifest).await?;
    let switched = stopping_off(ctx, (&project, &stack), &running, (&plan, &addressed));
    let (stopping, leaving_behind) = (switched.stop_command.clone(), switched.stopped.clone());

    // Only what is about to start. A service the switch keeps running already holds
    // its port and cannot clash with itself, and one it is stopping is giving a port
    // up rather than asking for it.
    let port_conflicts =
        crate::app::preflight::conflicting_ports(ctx, &manifest, &switched.started).await;
    let sweep = crate::app::project::swept(ctx, &project.topology).await;
    let copies = crate::app::project::copies(ctx, &manifest).await;

    let typed = crate::shell::offered(&command);
    let mut report = LifecycleReport {
        action: SWITCH.to_owned(),
        plan,
        command: command.clone(),
        command_line: typed.line,
        command_by_hand: typed.by_hand,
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
        switched: Some(switched),
        held: None,
        offer: None,
        unvetted: crate::overlay::unvetted(ctx),
        moves: crate::app::plugins::moving_in::on_offer(ctx, &manifest).await,
        guards,
        installing: Vec::new(),
        restarts: Vec::new(),
        created_again: crate::app::project::loose(ctx, &addressed, &networking.taken(&sweep)).await,
        swept: networking.swept_with(&sweep),
        left_over: networking.left_over(&sweep),
        still_going: Vec::new(),
        unsettled: Vec::new(),
        networks_created: networking.created,
        networks_recreated: networking.recreated,
        unwatched: sweep.unwatched(beside.passing.as_deref()),
        passing: beside.passing,
        fencing: beside.fencing,
        unfenced: super::fenced::held_back(&Action::Up, &project)?,
        narrowed: None,
        outside_fence: Vec::new(),
        unegressed: super::egressed::held_back(&Action::Up, &project)?,
        waiting: super::holding::wanting(ctx, &manifest),
        rendering: beside.rendering,
        unrendered: crate::app::project::unrendered(&project),
        forwarded: None,
        first: crate::model::FirstStart::default(),
    };

    if ctx.dry_run {
        report.first = super::first::rehearsed(ctx, &addressed).await;
        report.watched = crate::seed::run::unwatching(ctx, forms, &leaving_behind).await;
        return Ok(report);
    }
    super::before(ctx, &Action::Up, &addressed).await?;

    if let Some(stopping) = stopping {
        match stopped(ctx, &stopping, &leaving_behind, &mut report).await {
            Ok(true) => {}
            Ok(false) => {
                halfway::left(ctx, &mut report, SwitchHalf::Stop).await;
                return Ok(report);
            }
            Err(problem) => {
                return Err(halfway::ended(ctx, problem, &report, SwitchHalf::Stop).await);
            }
        }
    }

    sweep.taken_away(ctx).await;
    let starting = Starting {
        manifest: &manifest,
        command: &command,
        addressed: &addressed,
        installed,
        forms,
    };
    match Box::pin(coming_up(ctx, starting, (&copies, &renewal), &mut report)).await {
        Ok(()) => Ok(report),
        Err(problem) => Err(halfway::ended(ctx, problem, &report, SwitchHalf::Start).await),
    }
}

/// What the half of a switch that starts the new closure starts, and how.
struct Starting<'a> {
    /// The stack's manifest.
    manifest: &'a Manifest,
    /// The command that starts it.
    command: &'a [String],
    /// Each service it starts.
    addressed: &'a [String],
    /// Each service just installed, which its start judges no second time.
    installed: &'a [String],
    /// The forms switched to.
    forms: &'a [String],
}

/// Start what the new closure holds, once what it does not is down, and keep in `report` what
/// that came to.
async fn coming_up(
    ctx: &Ctx,
    starting: Starting<'_>,
    (copies, renewal): (&crate::app::project::Copies, &super::Renewal),
    report: &mut LifecycleReport,
) -> Result<(), Box<Problem>> {
    let Starting {
        manifest,
        command,
        addressed,
        installed,
        forms,
    } = starting;
    copies.made(ctx).await?;
    let held = renewal.carried_out(ctx).await?.installing(installed);
    let ran = super::registry::ran(ctx.narrator.as_ref(), &|| ctx.seams.runner.run(command)).await;
    let started = super::first::ran_or_judged(ctx, ran, Some((&held, addressed))).await?;
    report.status = started.status;
    report.compose_said = super::failing::said(ctx, &started);
    crate::app::autostart::noted(ctx, &Action::Up, forms, report);
    crate::app::scheduled::started(ctx, &Action::Up, report);
    report.outside_fence = crate::app::project::outside::left_outside(ctx, manifest).await;
    if !started.succeeded() {
        halfway::left(ctx, report, SwitchHalf::Start).await;
        report.first = super::first::started(ctx, &held, addressed).await;
        return Ok(());
    }

    // Waited for last rather than inside a branch, because what a switch started is
    // the same thing bringing a form up starts, and it is owed the same wait.
    let settling = (&Action::Up, addressed, &held);
    settled_into(ctx, manifest, report, settling).await
}

/// Each service the new closure holds: each in `addressed`, which the switch starts, and
/// each up already of `plan`'s own or in one of its profiles, one the project holds back
/// among them, which no start runs and the switch leaves as it stands.
fn holding(plan: &Plan, addressed: &[String], running: &[Service]) -> Vec<String> {
    let mut holds = addressed.to_vec();
    holds.extend(
        running
            .iter()
            .filter(|service| service.state.stoppable() && !addressed.contains(&service.id))
            .filter(|service| {
                plan.services.contains(&service.id) || plan.profiles.contains(&service.profile)
            })
            .map(|service| service.id.clone()),
    );
    holds
}

/// What a switch to `plan`, which starts `addressed`, moves of what is running, with the
/// command stopping what it leaves behind where it leaves anything, each service `project`
/// has lemonfiber write beside one of those among it.
fn stopping_off(
    ctx: &Ctx,
    (project, stack): (&crate::project::Project, &std::path::Path),
    running: &[Service],
    (plan, addressed): (&Plan, &[String]),
) -> Switched {
    let mut switched = moved(running, &holding(plan, addressed, running));
    if !switched.stopped.is_empty() {
        let behind = leaving(running, &switched.stopped);
        let mut stopping = switched.stopped.clone();
        stopping.extend(beside(&behind, project));
        let command = build(
            &behind,
            &ctx.settings,
            stack,
            &Action::Stop(stopping),
            ctx.environment,
        );
        let typed = crate::shell::offered(&command);
        switched.stop_command_line = typed.line;
        switched.stop_command_by_hand = typed.by_hand;
        switched.stop_command = Some(command);
    }
    switched
}

/// Each service lemonfiber writes itself in `project` that runs with what `plan` leaves
/// behind and with nothing else.
fn beside(plan: &Plan, project: &crate::project::Project) -> Vec<String> {
    let written = project.beside();
    crate::project::document::active(&project.text, &project.stopped_with(&plan.profiles))
        .into_iter()
        .filter(|service| written.contains(service))
        .collect()
}

/// What a switch moves, given what is running and what the new closure holds.
///
/// Pure, so the decision that matters can be read and tested without a daemon:
/// narrowing comes down entirely to which of these three lists a service lands in.
fn moved(running: &[Service], holds: &[String]) -> Switched {
    let up: Vec<&str> = running
        .iter()
        .filter(|service| service.state.stoppable())
        .map(|service| service.id.as_str())
        .collect();

    // Both of these are read out of the new closure rather than out of the survey,
    // so they arrive in the order the stack declares its services — the same order
    // the plan beside them in the report is in. They are exact complements: a
    // service the new shape holds is either already up or about to be started, and
    // one the operating system owns is neither.
    let kept: Vec<String> = holds
        .iter()
        .filter(|id| up.contains(&id.as_str()))
        .cloned()
        .collect();
    let started: Vec<String> = holds
        .iter()
        .filter(|id| !up.contains(&id.as_str()))
        .filter(|id| !host_managed(running, id.as_str()))
        .cloned()
        .collect();

    // Ordered so that whatever depends on a service goes down before it does — the
    // torrent client before the tunnel whose network it is using. The survey's own
    // order ranks by how badly a service is doing, which says nothing about a set that
    // is all going down together.
    let going: Vec<String> = running
        .iter()
        .filter(|service| service.state.stoppable())
        .filter(|service| !holds.contains(&service.id))
        .map(|service| service.id.clone())
        .collect();
    let stopped = stopping_order(running, &going);

    Switched {
        stopped,
        started,
        kept,
        ..Switched::default()
    }
}

/// Whether the stack says this one belongs to the operating system.
fn host_managed(running: &[Service], id: &str) -> bool {
    running
        .iter()
        .any(|service| service.id == id && service.state == State::HostManaged)
}

/// A plan naming only what a switch is leaving behind.
///
/// Compose can be handed a service name only when that service's profile is active,
/// so stopping what falls outside the new closure means naming the profiles being
/// *left* rather than the ones being arrived at. Naming the new closure's profiles
/// here would produce a command that quietly stopped nothing.
fn leaving(running: &[Service], stopping: &[String]) -> Plan {
    Plan {
        forms: Vec::new(),
        profiles: running
            .iter()
            .filter(|service| stopping.contains(&service.id))
            .map(|service| service.profile.clone())
            .collect(),
        services: stopping.to_vec(),
        dropped: Vec::new(),
        filtered: Vec::new(),
        footprint: crate::stack::closure::Footprint::default(),
        running: crate::stack::closure::Running::Unasked,
        vanished: Vec::new(),
        installing: Vec::new(),
        restarts: Vec::new(),
        offer: None,
    }
}

#[cfg(test)]
mod tests;
