//! The first start of a service the stack held back until the operator gave what it waits
//! for, or of one owed a proof: whatever starts it, it is claimed as soon as it answers,
//! stopped again where it cannot be, and asked the proofs it owes.
//!
//! A part held back is not running when install's first run claims, so the start that
//! first runs it is the first that can. A part nobody claimed answers whoever on the
//! network registers first, so no start leaves one running.

use std::collections::BTreeSet;

use super::recreated::Containers;
use crate::app::Ctx;
use crate::error::codes::life::UNCLAIMED_STOPPED;
use crate::error::{Problem, Remedy};
use crate::model::{FirstStart, Unclaimed, Unstopped};
use crate::stack::compose::Action;

/// What first starting each service held back or owed a proof that runs now came to,
/// where it was not running when `before` was read or the start `addressed` it: each claim
/// asked in front of it, each part that could not be claimed stopped again with what
/// started with it, and each proof owed what is left running. A part that ran unclaimed,
/// or was stopped unclaimed, is claimed again by the next start of it.
pub(crate) async fn started(ctx: &Ctx, before: &Containers, addressed: &[String]) -> FirstStart {
    let now = Containers::read(ctx).await;
    let started: Vec<String> = firsts(ctx)
        .into_iter()
        .filter(|service| now.ran(service) && (!before.ran(service) || addressed.contains(service)))
        .collect();
    ran(ctx, &started).await
}

/// What a start of `services` would ask, said and asked of nothing: each claim in front of
/// each of them that is not running and is held back or owed a proof, and each proof owed.
pub(crate) async fn rehearsed(ctx: &Ctx, services: &[String]) -> FirstStart {
    let now = Containers::read(ctx).await;
    let started: Vec<String> = firsts(ctx)
        .into_iter()
        .filter(|service| services.contains(service) && !now.ran(service))
        .collect();
    ran(ctx, &started).await
}

/// Each service whose start is a first start where it was not running: each the stack
/// holds back while the operator has given nothing, and each owed a proof.
fn firsts(ctx: &Ctx) -> BTreeSet<String> {
    let Ok(manifest) = ctx.stack.manifest() else {
        return BTreeSet::new();
    };
    let installed = crate::app::plugins::read(ctx)
        .map(|register| register.installed().to_vec())
        .unwrap_or_default();
    let mut firsts: BTreeSet<String> = crate::settings::run::holdable(ctx, &manifest, &installed)
        .into_iter()
        .collect();
    firsts.extend(
        installed
            .iter()
            .flat_map(crate::plugin::Installed::owed_proofs)
            .filter_map(|proof| proof.of),
    );
    firsts
}

/// The routine every first start of `started` runs once they answer their health: claim
/// in front of them, stop again each part not claimed with what started with it, and ask
/// the proofs owed what is left. A rehearsal names each claim and each proof and asks none.
async fn ran(ctx: &Ctx, started: &[String]) -> FirstStart {
    let mut first = FirstStart::default();
    if started.is_empty() {
        return first;
    }
    let asked = crate::seed::run::owning::claimed_at_start(ctx, started).await;
    let unclaimed: Vec<Unclaimed> = asked
        .iter()
        .filter_map(|one| {
            one.unheld().map(|why| Unclaimed {
                service: one.part.clone(),
                adapter: one.adapter.clone(),
                why,
            })
        })
        .collect();
    first.claimed = asked
        .into_iter()
        .map(|one| one.wiring)
        .filter(|wiring| wiring.state != crate::seed::State::AlreadyWired)
        .collect();
    if ctx.dry_run {
        first.proved = crate::app::plugins::owing::owed(ctx, started);
        return first;
    }
    let mut left: Vec<String> = started.to_vec();
    if !unclaimed.is_empty() {
        let parts: Vec<String> = unclaimed.iter().map(|one| one.service.clone()).collect();
        match stopped(ctx, &parts).await {
            Ok(addressed) => left.retain(|service| !addressed.contains(service)),
            Err(why) => {
                first.unstopped = parts
                    .iter()
                    .map(|service| Unstopped {
                        service: service.clone(),
                        because: format!("nothing it trusts holds it, and {why}"),
                    })
                    .collect();
            }
        }
    }
    first.unclaimed = unclaimed;
    let owing = crate::app::plugins::owing::asked(ctx, &left).await;
    first.proved = owing.proved;
    first.stopped.extend(owing.stopped);
    first.unstopped.extend(owing.unstopped);
    first.unasked = owing.unasked;
    first
}

/// Nothing where `first` left no part it could not claim.
///
/// # Errors
///
/// [`UNCLAIMED_STOPPED`], naming each part it could not claim, the adapter asked to claim
/// it and why it could not, and each that could not be stopped again and is still running.
pub(crate) fn refused(first: &FirstStart) -> Result<(), Box<Problem>> {
    if first.unclaimed.is_empty() {
        return Ok(());
    }
    let named: Vec<&str> = first
        .unclaimed
        .iter()
        .map(|one| one.service.as_str())
        .collect();
    let said: Vec<String> = first
        .unclaimed
        .iter()
        .map(|one| {
            format!(
                "{}, claimed through {}: {}",
                one.service, one.adapter, one.why
            )
        })
        .chain(first.unstopped.iter().map(|one| {
            format!(
                "{} is still running, though it was to be stopped again: {}",
                one.service, one.because
            )
        }))
        .collect();
    Err(Box::new(
        Problem::new(
            UNCLAIMED_STOPPED,
            format!(
                "{} could not be claimed when it first started, so it was stopped again",
                named.join(", ")
            ),
            "A part nobody holds answers whoever on the network registers first, so it was \
             stopped with each service started with it. Every value given was kept.",
            Remedy::new(
                "Put right what stopped the claim, then start a form that holds it: that start \
                 claims it again",
            ),
        )
        .with_detail(said.join("; ")),
    ))
}

/// `parts` stopped, with each service declared `with` one of them: every service the stop
/// addressed, or why the engine did not stop them.
async fn stopped(ctx: &Ctx, parts: &[String]) -> Result<Vec<String>, String> {
    let action = Action::Stop(parts.to_vec());
    let invocation = super::invocation(ctx, &[], &action)
        .await
        .map_err(|problem| problem.summary)?;
    let said = match ctx.seams.runner.run(&invocation.command).await {
        Ok(output) if output.succeeded() => Ok(invocation.addressed.clone()),
        Ok(refused) => Err(format!(
            "the container engine would not stop it: {}",
            refused.stderr.trim()
        )),
        Err(why) => Err(why.to_string()),
    };
    super::halted::after(ctx, &action, &invocation.addressed).await;
    said
}

#[cfg(test)]
mod tests;
