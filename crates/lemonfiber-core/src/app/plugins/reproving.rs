//! Asking an installed plugin's adapters again whether they speak what they declare,
//! and clearing every answer kept against the plugin where each one does.
//!
//! Named on its own it says what it would ask and what a pass would clear, and asks
//! nothing; answered with the offer that reading named, it asks. A service of the plugin a proof
//! owed it did not hold for is asked it again, started for that where it is held back.

use crate::error::codes::plugin::NOTHING_TO_PROVE;
use crate::error::{Diagnose as _, Problem};
use crate::model::FirstStart;
use crate::plugin::program::Starting;
use crate::plugin::{Installed, Installs, Proving, Register, Reproof, Verdict};
use crate::ports::docker::{Container, Lifecycle};
use crate::settings::restarting::first_started;
use crate::stack::compose::Action;

use super::super::Ctx;
use super::{conformance, offering, proving, Consent};

/// What proving a plugin again is called where it holds the stack.
const PROVING: &str = "plugin prove";

/// Prove `plugin` again, or say what proving it would ask. Each service of it a proof owed it did
/// not hold for is asked that proof first: where it runs, or once a first start of it started it.
///
/// # Errors
///
/// Where nothing by that name is installed, where what is kept against it cannot be
/// read, where the yes names a reading that has since moved, where anything but its proofs holds
/// such a service back, where another act holds the stack, and where there is no
/// stack its adapters were written into.
pub(crate) async fn prove(
    ctx: &Ctx,
    held: Register,
    plugin: &str,
    consent: &Consent,
) -> Result<Installs, Box<Problem>> {
    let reading = Reading::of(ctx, &held, plugin, consent).await?;
    let failing = [&reading.proof.starts[..], &reading.proof.runs[..]].concat();
    if !reading.acting {
        let mut proof = reading.proof;
        if !failing.is_empty() {
            proof.first = crate::app::engine::first::rehearsed(ctx, &failing).await;
        }
        return Ok(answering(&held, proof, reading.offer));
    }
    if failing.is_empty() {
        let proof = asked(ctx, &reading.proved, reading.proof).await?;
        return Ok(answering(&held, proof, reading.offer));
    }
    let claim = crate::app::engine::claimed(ctx, PROVING).await?;
    let done = Box::pin(first_asked(ctx, plugin, consent)).await;
    crate::app::engine::released(claim).await;
    done
}

/// [`prove`] with the stack held, over the record as it stands then. What runs is asked before
/// anything starts, since a start may create again what it takes along; where one of those could
/// not be stopped nothing is started.
async fn first_asked(ctx: &Ctx, plugin: &str, consent: &Consent) -> Result<Installs, Box<Problem>> {
    let reading = Reading::of(ctx, &super::read(ctx)?, plugin, consent).await?;
    let mut proof = reading.proof;
    let owing = super::owing::asked_as_they_run(ctx, &proof.runs).await;
    if owing.unstopped.is_empty() && !proof.starts.is_empty() {
        (proof.unstarted, proof.first) = first_started(ctx, &proof.starts).await;
    } else if !proof.starts.is_empty() {
        let said = format!(
            "{} was not started, since what runs beside it could not be stopped",
            proof.starts.join(", ")
        );
        proof.unstarted = Some(said.into());
    }
    let first = &mut proof.first;
    first.proved.extend(owing.proved);
    first.stopped.extend(owing.stopped);
    first.unstopped.extend(owing.unstopped);
    first.unasked = first.unasked.take().or(owing.unasked);
    let held = super::read(ctx)?;
    let proved = super::absent::named(&held, plugin, NOTHING_TO_PROVE, "Nothing more was asked.")?;
    let proof = asked(ctx, &proved, proof).await?;
    Ok(answering(&held, proof, reading.offer))
}

/// What proving a plugin again is read as before anything is asked.
struct Reading {
    /// The plugin as the record holds it.
    proved: Installed,
    /// What it would ask, nothing of it asked yet.
    proof: Reproof,
    /// What it is offered as.
    offer: String,
    /// Whether that was agreed to and is no rehearsal.
    acting: bool,
}

impl Reading {
    /// The reading of `plugin` in `held`, as `consent` answers it.
    ///
    /// # Errors
    ///
    /// Every refusal [`prove`] makes before anything starts.
    async fn of(
        ctx: &Ctx,
        held: &Register,
        plugin: &str,
        consent: &Consent,
    ) -> Result<Self, Box<Problem>> {
        let proved = super::absent::named(held, plugin, NOTHING_TO_PROVE, "Nothing was asked.")?;
        let kept: Vec<_> = conformance::held(ctx)?
            .into_iter()
            .filter(|one| one.plugin == plugin)
            .collect();
        let offer = offering::proving(&proved, &kept);
        let acting = offering::acting(ctx, consent, plugin, &offer, &offering::PROVING, &[])?;
        let (runs, starts) = parted(ctx, proved.failing()).await?;
        let proofs = speaking(&proved)
            .map(|placed| crate::plugin::speaking(&placed.service))
            .chain(proved.run_proofs.iter().map(crate::plugin::run_proof))
            .collect();
        Ok(Self {
            offer,
            acting,
            proof: Reproof {
                plugin: plugin.to_owned(),
                proofs,
                kept,
                asked: acting,
                cleared: false,
                starts,
                runs,
                unstarted: None,
                first: FirstStart::default(),
            },
            proved,
        })
    }
}

/// Each service of `installed` that says what it speaks.
fn speaking(installed: &Installed) -> impl Iterator<Item = &crate::plugin::Placed> {
    let services = installed.services.iter();
    services.filter(|placed| !placed.speaks.is_empty())
}

/// `failing` parted into each that runs, since it could not be stopped, and each to start.
///
/// # Errors
///
/// The refusal of a start naming one to start that anything but its proofs holds back, or that the
/// engine did not say which of them run, so nothing that runs is taken for stopped.
async fn parted(
    ctx: &Ctx,
    failing: Vec<String>,
) -> Result<(Vec<String>, Vec<String>), Box<Problem>> {
    if failing.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    let held = ctx.seams.engine.list(&ctx.settings.project).await;
    let held = held.map_err(|why| Box::new(why.problem()))?;
    let is_live = |one: &&Container| {
        matches!(
            one.lifecycle,
            Lifecycle::Running | Lifecycle::Paused | Lifecycle::Restarting
        )
    };
    let running: Vec<&String> = held
        .iter()
        .filter(is_live)
        .map(|one| &one.service)
        .collect();
    let (runs, starts): (Vec<String>, Vec<String>) = failing
        .into_iter()
        .partition(|service| running.contains(&service));
    if !starts.is_empty() {
        let rehearsing = ctx.clone().rehearsing();
        let start = Action::Start(starts.clone());
        Box::pin(crate::app::engine::invocation_proving(&rehearsing, &start)).await?;
    }
    Ok((runs, starts))
}

/// `proof` once each proof of `proved` it names was asked, but those its first start asked already,
/// and what is kept against the plugin cleared where every one of them held.
///
/// # Errors
///
/// Where there is no stack its adapters were written into.
async fn asked(ctx: &Ctx, proved: &Installed, mut proof: Reproof) -> Result<Reproof, Box<Problem>> {
    let stack = &super::super::project::directory(ctx)
        .ok_or_else(|| Box::new(super::writing::nowhere_to_write(&proof.plugin)))?;
    let deadline = ctx.seams.clock.now() + ctx.patience;
    let first = &proof.first;
    let upstream = if proof.runs.is_empty() {
        proving::Upstream::MayRestart
    } else {
        proving::Upstream::StaysAsItRuns
    };
    let count = speaking(proved).count();
    for stated in &mut proof.proofs {
        stated.came_to = known(first, stated);
    }
    let spoken = speaking(proved).zip(proof.proofs.iter_mut());
    for (placed, stated) in spoken.filter(|(_, stated)| stated.came_to.is_none()) {
        let came_to = proving::spoken(ctx, stack, (proved, upstream), placed, deadline).await;
        stated.said = proving::said(ctx, &placed.service, &came_to).await;
        stated.came_to = Some(came_to);
    }
    let reran = proof.proofs.iter_mut().skip(count);
    let reran = proved.run_proofs.iter().zip(reran);
    for (run, stated) in reran.filter(|(_, stated)| stated.came_to.is_none()) {
        stated.came_to = Some(rerun(ctx, proved, run).await);
    }
    let is_settled = proof.unstarted.is_none()
        && first.stopped.is_empty()
        && first.unclaimed.is_empty()
        && first.unasked.is_none()
        && proving::held(&first.proved);
    proof.cleared = is_settled
        && proving::held(&proof.proofs)
        && conformance::cleared(ctx, &proof.plugin).is_ok();
    Ok(proof)
}

/// What `stated` came to where `first` asked it already, or stopped again what it is asked of.
fn known(first: &FirstStart, stated: &Proving) -> Option<Verdict> {
    let asked = first.proved.iter().find(|one| one.proof == stated.proof);
    let came_to = asked.and_then(|one| one.came_to.clone());
    let of = stated.of.as_ref();
    let is_stopped = of.is_some_and(|of| first.stopped.contains(of));
    came_to.or_else(|| is_stopped.then(|| unproven("its service was stopped again")))
}

/// What running one of `installed`'s run proofs again came to, with the starting files
/// kept for it when it was installed.
pub(super) async fn rerun(
    ctx: &Ctx,
    installed: &Installed,
    run: &crate::plugin::RunProof,
) -> Verdict {
    let Some(placed) = installed
        .services
        .iter()
        .find(|one| one.service == run.service)
    else {
        return unproven("its service is not in the record of what is installed");
    };
    let Some(root) = super::kept::root(ctx, &installed.plugin) else {
        return unproven("there is nowhere configured that its starting files are kept");
    };
    let starting = Starting {
        root: &root,
        service: &run.service,
    };
    if placed.starting.as_deref()
        != crate::plugin::program::starting_digest(Some(starting))
            .ok()
            .as_deref()
    {
        return unproven("the starting files kept when it was installed are not as they were then");
    }
    proving::running(ctx, placed, &run.run, &run.expect, &root).await
}

/// Unproven, for `why`.
fn unproven(why: &str) -> Verdict {
    Verdict::Unproven {
        why: why.to_owned(),
    }
}

/// What proving came to, beside everything installed.
fn answering(held: &Register, proof: Reproof, offer: String) -> Installs {
    Installs {
        demand: None,
        nonconforming: Vec::new(),
        proof: Some(proof),
        agreement: Some(offer),
        rehearsed: false,
        installed: held.installed().to_vec(),
        install: None,
        removal: None,
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unsettled: Vec::new(),
        watched: None,
        unproxied: false,
    }
}
