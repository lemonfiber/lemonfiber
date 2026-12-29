//! What lemonfiber does when this machine has just started, and what it says about
//! it afterwards.
//!
//! Docker's restart policies bring *containers* back, and only once the engine
//! behind them is running. Everything else about a restart was nobody's: which form
//! should come back, whether the operator had deliberately stopped it, whether the
//! network had arrived yet, whether the tunnel re-established on the same forwarded
//! port — and, when any of that went wrong, whether anybody would ever find out.
//! This is the run that answers all of it, and the sentence that reaches the
//! operator afterwards.
//!
//! **What the engine brought back is put right first.** It starts its containers before anything
//! of lemonfiber's runs, so before anything else the data location is looked for, and what ran
//! while it was not there is restarted where it turns up and stopped where it stays away.
//!
//! **It is a start with four questions in front of it and two behind it.** In front:
//! has this machine actually restarted since the stack was last brought back, was
//! autostart asked for, was the stack stopped on purpose, and is this a laptop on its
//! battery. Behind: did the stack settle, and did the tunnel and its forwarded port
//! come back with it. Only the middle step runs Compose, and it is the ordinary start
//! every surface runs — a second way of starting the stack would be a second thing to
//! keep true, and the one nobody watches is the one that stops being true.
//!
//! **Nothing here is a new way of failing.** A boot that could not start the stack
//! raises one condition under one check, which is what makes ten failed boots one
//! ongoing problem rather than ten notifications; and the reason is said at the next
//! thing the operator types rather than into a log file they will not read, because
//! the whole failure mode this feature exists for is *not noticing*.

use std::collections::BTreeSet;
use std::time::Duration;

use crate::condition::Fault;
use crate::doctor::{Category, Narrowing, Verdict};
use crate::error::{Problem, Remedy, Severity, State};
use crate::model::{BootOutcome, BootTunnel, LifecycleReport};
use crate::ports::machine::Power;
use crate::stack::closure::Plan;
use crate::stack::compose::Action;

use super::engine::grounded::Standing;
use super::watch::over::{self, Halt, Over, Turned};
use super::Ctx;

/// The check a boot that did not bring the stack back is filed under.
///
/// One name for every way it can go wrong, and that is the whole point: a condition
/// is keyed by check, so a machine that has failed to come back after nine restarts
/// holds one condition raised nine days ago rather than nine of them — which is the
/// difference between telling the operator something and training them to ignore it.
pub const CHECK: &str = "boot.start";

/// The kind of event it is, shared by every instance of it.
pub(crate) const KIND: &str = "boot.failed";

/// What a boot run is called in the report it produces.
///
/// Not a Compose verb, and the field it lands in has carried one before: what an
/// operator wants at the top of this report is which run it was, and "up" would make
/// a login indistinguishable from something they typed.
const BOOT: &str = "boot";

/// How many times a start at a login is tried before it is reported as failed.
///
/// A wired host can be ready to run things before its address has arrived, which is
/// the failure this budget exists for — and the honest answer to it is to try again
/// rather than to probe for a network, because what "the network is up" means to the
/// stack is whether its own gateway can reach its provider, and nothing here can
/// establish that without starting it.
const TRIES: u32 = 5;

/// How long it leaves between tries.
///
/// Half a minute rather than the hundreds of milliseconds the retrying transport
/// uses. That one is budgeted for a request that met a busy server; this is budgeted
/// for an address that has not been handed out yet, and the two are minutes apart.
const BETWEEN: Duration = Duration::from_secs(30);

/// How many times it asks the container engine whether it is there yet.
///
/// Docker Desktop takes the better part of a minute to come up after a login, so a
/// boot run that asked once would report every Mac in the world as having failed.
const LOOKS: u32 = 60;

/// How long it leaves between those.
const AGAIN: Duration = Duration::from_secs(2);

/// What a yes to starting with this machine comes to while nothing of lemonfiber's runs at a
/// restart.
const UNLOOKED: &str = "you asked for the stack to come back with this machine. Docker brings \
                        back what was running where it starts by itself, and nothing of \
                        lemonfiber's runs then: nothing tells you that your data drive is \
                        missing or that a service stayed away, and a new VPN port is not passed \
                        on";

/// [`UNLOOKED`], where the operator asked for the stack to come back with this machine and
/// the start at boot is not installed.
pub(crate) async fn unlooked(ctx: &Ctx) -> Option<&'static str> {
    if !crate::autostart::run::load(ctx).wanted().on_boot() {
        return None;
    }
    let name = crate::app::command::Hostable::Boot.name();
    let held = ctx.seams.hosting.standing(name).await.ok()?;
    (held.standing == crate::ports::hosting::Standing::Absent).then_some(UNLOOKED)
}

mod kept;
mod telling;

pub(crate) use kept::booted;
pub(crate) use telling::reported;

/// Bring back what this machine was running, if anything should come back at all.
///
/// # Errors
///
/// Returns the [`Problem`] a surface should render where the start itself could not
/// be carried out — a stack that cannot be read, a data location that never appeared,
/// services that never settled. A run that declines to start anything is not an
/// error: declining is the correct answer to three of the four questions in front of
/// it, and the report says which.
pub(crate) async fn at_boot(ctx: &Ctx) -> Result<LifecycleReport, Box<Problem>> {
    waited(ctx, LOOKS, AGAIN, TRIES, BETWEEN).await
}

/// `report` less what its start left unsettled, which the run at boot keeps with what it came
/// to: nobody asked for that start, and the stack is back.
fn kept_apart(report: LifecycleReport) -> LifecycleReport {
    LifecycleReport {
        unsettled: Vec::new(),
        ..report
    }
}

/// The same run with its waiting spelled out, so a test can drive it without sitting
/// through the minutes a real login takes.
async fn waited(
    ctx: &Ctx,
    looks: u32,
    again: Duration,
    tries: u32,
    between: Duration,
) -> Result<LifecycleReport, Box<Problem>> {
    if let Some(missing) = over_a_missing_drive(ctx, (looks, again)).await {
        raised(ctx, &missing.summary, WROTE_ELSEWHERE);
        kept::acted(ctx).await;
        let said = Some(missing.summary.as_str());
        kept::verified(ctx, BootOutcome::Failed, None, BootTunnel::NotChecked, said).await;
        return Err(missing);
    }
    if already(ctx).await {
        return Ok(nothing_started(ALREADY_DONE));
    }
    let forms = match asked_for(ctx).await {
        Ok(forms) => forms,
        Err(held) => {
            kept::declined(ctx, &held).await;
            return Ok(nothing_started(&held));
        }
    };

    // The engine first, because on two of the four platforms it is a desktop
    // application that has only just been asked to start itself. Nothing is written
    // down as acted on here: an engine that never came up is a boot worth trying
    // again, and the operator running anything at all is when it gets tried.
    if !reachable(ctx, looks, again).await {
        raised(ctx, ENGINE_NEVER_CAME, NOTHING_CAME_BACK);
        kept::declined(ctx, ENGINE_NEVER_CAME).await;
        return Ok(nothing_started(ENGINE_NEVER_CAME));
    }

    let outcome = tried(ctx, &forms, tries, between).await;
    kept::acted(ctx).await;
    match outcome {
        Err(problem) => {
            raised(ctx, &problem.summary, NOTHING_CAME_BACK);
            let said = Some(problem.summary.as_str());
            kept::verified(ctx, BootOutcome::Failed, None, BootTunnel::NotChecked, said).await;
            Err(problem)
        }
        Ok(outcome) if !came_up(&outcome) && !outcome.installing.is_empty() => {
            let said = waits(&outcome);
            raised(ctx, &said, NOTHING_CAME_BACK);
            let waiting = BootOutcome::WaitingForInstall;
            let tunnel = BootTunnel::NotChecked;
            kept::verified(ctx, waiting, Some(&outcome), tunnel, Some(&said)).await;
            Ok(outcome)
        }
        Ok(outcome) if !came_up(&outcome) => {
            raised(ctx, COMPOSE_REFUSED, NOTHING_CAME_BACK);
            let (failed, tunnel) = (BootOutcome::Failed, BootTunnel::NotChecked);
            kept::verified(ctx, failed, Some(&outcome), tunnel, Some(COMPOSE_REFUSED)).await;
            Ok(outcome)
        }
        Ok(outcome) => {
            confirmed(ctx, &outcome).await;
            Ok(kept_apart(outcome))
        }
    }
}

/// Put right what the engine brought back before the data drive was there: restart it where
/// the drive turned up behind it, and stop it where the drive stays away, answering then what
/// is missing and what was stopped. Nothing where nothing had to be stopped.
async fn over_a_missing_drive(ctx: &Ctx, looks: (u32, Duration)) -> Option<Box<Problem>> {
    let root = ctx.settings.data_root.as_deref().filter(|_| !ctx.dry_run)?;
    let volume = ctx.seams.volume.as_ref();
    let forms = super::autostart::load(ctx).forms().to_vec();
    let turned = match over::looked(ctx, volume, root).await? {
        Standing::Unsaid => return None,
        Standing::On(_) => None,
        Standing::Away(_) => Some(over::awaited(ctx, volume, root, looks).await),
    };
    let (tries, again) = looks;
    if matches!(turned, Some(Turned::Away(_))) && !reachable(ctx, tries, again).await {
        return None;
    }
    let ran = Over::forms(ctx, root, &forms, BOOT).await;
    match turned {
        None => ran.restart_blind().await,
        Some(Turned::Up(_)) => ran.restart().await,
        Some(Turned::Quiet) => {}
        Some(Turned::Away(why)) => {
            let halt = ran.stop(again).await;
            return (!halt.found_nothing()).then(|| Box::new(missing(&why, &halt, &forms)));
        }
    }
    None
}

/// The problem of a data drive that stayed away after a restart while services ran over where
/// it was.
fn missing(why: &Problem, halt: &Halt, forms: &[String]) -> Problem {
    let mut said = vec![format!("The data drive is missing: {}", why.summary)];
    if !halt.services.is_empty() {
        said.push(format!("Stopped: {}", halt.services.join(", ")));
    }
    for one in &halt.unstopped {
        said.push(format!(
            "{} could not be stopped: {}",
            one.service, one.because
        ));
    }
    for one in &halt.outside {
        said.push(format!(
            "{} still runs over it; {} stops it",
            one.service,
            one.command.join(" ")
        ));
    }
    Problem::new(
        why.code,
        said.join(". "),
        WROTE_ELSEWHERE,
        Remedy::new("Connect the data drive, then start the stack")
            .with_detail(over::starts_again(forms)),
    )
    .in_state(State::Guided)
}

/// What services that ran over a missing data drive cost.
const WROTE_ELSEWHERE: &str =
    "Docker had started them before lemonfiber could look, so they wrote to this machine's own \
     disk in place of the drive. What they wrote there was left as it is";

/// What to say where the engine never turned up.
pub(crate) const ENGINE_NEVER_CAME: &str =
    "the container engine never answered, so nothing could be started";

/// What to say where Compose ran and would not bring the stack up.
const COMPOSE_REFUSED: &str = "the stack would not start";

/// What to say where this restart has already been dealt with.
const ALREADY_DONE: &str = "this machine has not restarted since the stack was last brought back";

/// What an operator on a battery is told, and what it takes to change it.
///
/// The setting is interpolated rather than written out, the way every other sentence
/// that names one does it: a name spelled in two places is a name that stops matching
/// when one of them is renamed, and the operator is the one who finds out.
fn on_battery_said() -> String {
    format!(
        "this machine is running on its battery, and a media stack started on one empties it \
         in an afternoon — set {} to on if you would rather it started anyway",
        crate::config::AUTOSTART_ON_BATTERY_KEY
    )
}

/// Which forms should come back, or why none should.
///
/// Four questions, cheapest first rather than most important first: reading a record
/// costs nothing and asking about the battery costs a process, so a machine that was
/// never asked to start anything never asks its battery about it.
async fn asked_for(ctx: &Ctx) -> Result<Vec<String>, String> {
    let returning = super::autostart::load(ctx);
    let forms = match returning.at_boot() {
        Ok(forms) => forms.to_vec(),
        Err(held) => return Err(held.said().to_owned()),
    };
    if on_battery(ctx).await {
        return Err(on_battery_said());
    }
    Ok(forms)
}

/// Whether this run has already acted on this restart.
///
/// A machine that will not say when it started reads as not yet acted on: a second
/// start is a Compose command that changes nothing, and the alternative — declining
/// because the moment could not be read — would be a machine that never comes back.
async fn already(ctx: &Ctx) -> bool {
    let Some(at) = ctx.started.at().await else {
        return false;
    };
    kept::held(ctx).at == Some(at)
}

/// Whether this machine is on its battery and nobody said to start anyway.
///
/// A machine that will not say where its power comes from is not a machine on a
/// battery. A desktop has no power report and no mains adapter to read, and holding
/// a media server's stack back on every restart because a file was missing would be
/// the expensive way round of the two.
async fn on_battery(ctx: &Ctx) -> bool {
    !ctx.settings.autostart_on_battery && matches!(ctx.power.source().await, Some(Power::Battery))
}

/// Wait until the container engine answers, or give up.
///
/// Asked through the ordinary listing rather than through a probe of its own: what
/// this needs to know is whether the thing every later step talks to is talking, and
/// a second way of asking would be a second answer to disagree with.
pub(super) async fn engine_in_time(ctx: &Ctx) -> bool {
    reachable(ctx, LOOKS, AGAIN).await
}

/// [`engine_in_time`], with its waiting spelled out.
async fn reachable(ctx: &Ctx, looks: u32, again: Duration) -> bool {
    if ctx.seams.engine.list(&ctx.settings.project).await.is_ok() {
        return true;
    }
    ctx.narrator
        .say("waiting for the container engine to start")
        .await;
    for _ in 0..looks {
        tokio::time::sleep(again).await;
        if ctx.seams.engine.list(&ctx.settings.project).await.is_ok() {
            return true;
        }
    }
    false
}

/// Start the forms, trying again while there is budget left.
///
/// The ordinary start, run again rather than a start with a retry built into it: what
/// fails at a login fails for reasons that clear on their own — an address that has
/// not arrived, a mount still coming up — and what does not clear on its own fails
/// the same way five times and is reported.
async fn tried(
    ctx: &Ctx,
    forms: &[String],
    tries: u32,
    between: Duration,
) -> Result<LifecycleReport, Box<Problem>> {
    let ctx = &ctx.clone().by_itself();
    let waiting = super::engine::without_waiting(ctx, forms).await?;
    if let Some((started, offline)) = &waiting {
        if started.is_empty() {
            let mut report = nothing_started(&format!(
                "{} waits for its install from this build",
                super::engine::plugins_of(offline)
            ));
            report.installing.clone_from(&offline.installs);
            report.offer.clone_from(&offline.offer);
            return Ok(report);
        }
    }
    let action = waiting
        .as_ref()
        .map_or(Action::Up, |(started, _)| Action::Start(started.clone()));
    let mut outcome = super::engine::booted(ctx, forms, &action).await;
    for attempt in 1..tries {
        if outcome.as_ref().is_ok_and(came_up) {
            break;
        }
        ctx.narrator
            .say(&format!(
                "the stack did not start; trying again ({attempt} of {})",
                tries.saturating_sub(1)
            ))
            .await;
        tokio::time::sleep(between).await;
        let earlier = outcome.map_or_else(|_| Vec::new(), |report| report.unsettled);
        outcome = super::engine::booted(ctx, forms, &action)
            .await
            .map(|report| LifecycleReport {
                unsettled: crate::seed::run::left(earlier, report.guards.iter()),
                ..report
            });
    }
    outcome.map(|mut report| {
        if let Some((_, offline)) = waiting {
            report.installing = offline.installs;
            report.offer = offline.offer;
        }
        report
    })
}

/// Whether an attempt brought the stack up.
fn came_up(report: &LifecycleReport) -> bool {
    report.status == Some(0)
}

/// Confirm the stack actually came back, tunnel and forwarded port included.
///
/// The start has already waited for the services to be usable and reconciled the
/// forwarded port, which is the half a running stack can prove for itself. This is
/// the other half: a tunnel that came back on a different address, a killswitch that
/// is not holding, a client that could not be moved onto the port the provider grants
/// now. Everything it asks is a check that already existed and that nothing asked
/// after a restart.
///
/// A part left waiting for its install is said where nothing more pressing is.
async fn confirmed(ctx: &Ctx, report: &LifecycleReport) {
    let (outcome, tunnel, said) = match tunnel(ctx).await {
        BootTunnel::NotEstablished { said } => {
            raised(ctx, &said, TUNNEL_UNPROVEN);
            let tunnel = BootTunnel::NotEstablished { said: said.clone() };
            (BootOutcome::Failed, tunnel, Some(said))
        }
        tunnel if !report.installing.is_empty() => {
            let said = waits(report);
            raised(ctx, &said, WAITING_COSTS);
            (BootOutcome::WaitingForInstall, tunnel, Some(said))
        }
        tunnel => {
            observed(ctx, None);
            (BootOutcome::Passed, tunnel, None)
        }
    };
    kept::verified(ctx, outcome, Some(report), tunnel, said.as_deref()).await;
}

/// What a boot that left parts waiting for their install says.
fn waits(report: &LifecycleReport) -> String {
    let plugins: Vec<&str> = report
        .installing
        .iter()
        .map(|one| one.plugin.as_str())
        .collect();
    format!(
        "{} waits for its install from this build, so it and what runs through it did not \
         start; lemonfiber up {}",
        plugins.join(", "),
        if report.offer.is_some() {
            "offers the install"
        } else {
            "says why it could not be read"
        }
    )
}

/// What a part left waiting for its install costs while it waits.
const WAITING_COSTS: &str =
    "the rest of the stack is back, and what the waiting part fills stays unfilled until the \
     install is agreed to";

/// What the trust checks found of the tunnel after the stack came back.
///
/// Narrowed to the tunnel, because that is the part of a restart that does not look
/// after itself: containers come back under their own restart policies, and a tunnel
/// comes back with a new address and, commonly, a different forwarded port. An
/// unreadable stack leaves this unchecked rather than wrong — a diagnosis that could
/// not run has established nothing, and reporting that as a failed boot would be the
/// comfortable falsehood — and held needs a check of it that passed.
async fn tunnel(ctx: &Ctx) -> BootTunnel {
    super::engine::diagnose(ctx, &Narrowing::Category(Category::Vpn), false)
        .await
        .map_or(BootTunnel::NotChecked, |report| found(&report.findings))
}

/// What `findings` of the tunnel come to: not established where one failed or warned,
/// held where one passed, and otherwise not checked.
fn found(findings: &[crate::doctor::Finding]) -> BootTunnel {
    let named: Vec<&str> = findings
        .iter()
        .filter(|finding| matches!(finding.verdict, Verdict::Fail(_) | Verdict::Warn(_)))
        .map(|finding| finding.check.as_str())
        .collect();
    if !named.is_empty() {
        return BootTunnel::NotEstablished {
            said: format!(
                "the stack came back and its tunnel did not: {}",
                named.join(", ")
            ),
        };
    }
    if findings
        .iter()
        .any(|finding| matches!(finding.verdict, Verdict::Pass { .. }))
    {
        BootTunnel::Held
    } else {
        BootTunnel::NotChecked
    }
}

/// Record that this boot did not come back, with the reason and what it costs.
///
/// The cost is passed in rather than fixed here: a stack that never started and one
/// that started without a proven tunnel are the same check and not the same loss,
/// and one sentence covering both would be true of neither.
fn raised(ctx: &Ctx, said: &str, means: &str) {
    let fault = Fault::new(
        KIND,
        Severity::Warning,
        said,
        means,
        Remedy::new("Bring it back").with_detail("lemonfiber up"),
    )
    .or_else(Remedy::new("See what stopped it").with_detail("lemonfiber doctor"));
    observed(ctx, Some(&fault));
}

/// What a machine that restarted without its stack costs the operator.
const NOTHING_CAME_BACK: &str =
    "nothing has been running since this machine started — no downloads, no imports, and \
     nothing to watch";

/// What a stack that came back without a proven tunnel costs.
const TUNNEL_UNPROVEN: &str =
    "the stack is back but its tunnel is not established, so the download client's traffic \
     cannot be assumed to be protected";

/// Put what this boot came to into the store the next interaction reads.
///
/// The store keeps `since` untouched while a fault stays raised and counts a
/// recurrence only when one returns, so a machine that has failed to come back nine
/// times running holds one condition rather than nine — which is the whole of what
/// "report a recurring condition once" needs, and the reason this writes a condition
/// rather than a line somewhere.
fn observed(ctx: &Ctx, fault: Option<&Fault>) {
    if ctx.dry_run {
        return;
    }
    let mut conditions = super::conditions::load(ctx);
    conditions.observe(CHECK, fault, ctx.stamp());
    super::conditions::save(ctx, &conditions);
}

/// A report for a run that started nothing, and the reason it did not.
pub(crate) fn nothing_started(reason: &str) -> LifecycleReport {
    LifecycleReport {
        action: BOOT.to_owned(),
        plan: Plan {
            forms: Vec::new(),
            profiles: BTreeSet::new(),
            services: Vec::new(),
            dropped: Vec::new(),
            filtered: Vec::new(),
            footprint: crate::stack::closure::Footprint::default(),
            running: crate::stack::closure::Running::Unasked,
            vanished: Vec::new(),
            installing: Vec::new(),
            restarts: Vec::new(),
            offer: None,
        },
        command: Vec::new(),
        rehearsed: false,
        status: None,
        compose_said: None,
        services: Vec::new(),
        condition: None,
        stack_edits: Vec::new(),
        port_conflicts: Vec::new(),
        forwarding: None,
        forwarded: None,
        secured: None,
        watched: None,
        switched: None,
        held: Some(reason.to_owned()),
        offer: None,
        unvetted: None,
        moves: Vec::new(),
        guards: Vec::new(),
        installing: Vec::new(),
        restarts: Vec::new(),
        swept: Vec::new(),
        networks_created: Vec::new(),
        networks_recreated: Vec::new(),
        passing: None,
        unwatched: None,
        left_over: Vec::new(),
        still_going: Vec::new(),
        unsettled: Vec::new(),
        fencing: None,
        unfenced: Vec::new(),
        outside_fence: Vec::new(),
        unegressed: Vec::new(),
        waiting: Vec::new(),
        rendering: None,
        unrendered: Vec::new(),
        first: crate::model::FirstStart::default(),
    }
}

#[cfg(test)]
mod tests;
