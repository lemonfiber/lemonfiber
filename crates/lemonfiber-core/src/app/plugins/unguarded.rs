//! The services an act leaves without the one guard whose network they run inside: each that
//! runs is stopped, since nothing but that guard keeps it off the internet, and each an act
//! gives one to again is started where a running form holds it.

use std::collections::BTreeSet;

use lemonfiber_manifest::Manifest;

use crate::app::putting_back::Left;
use crate::app::Ctx;
use crate::error::Remedy;
use crate::model::{Unsettled, Waiting, Wanted};
use crate::plugin::{Installed, Register};
use crate::settings::{restarting, run};
use crate::wiring::{Chosen, Substitution};

/// What the step stopping them is called where it does not come through.
const STEP: &str = "services left without their guard";

/// Each running service of `manifest`'s and `installed`'s that has no guard to run behind.
pub(super) async fn running(
    ctx: &Ctx,
    manifest: &Manifest,
    installed: &[Installed],
) -> Vec<String> {
    let without = without(&run::waiting(ctx, manifest, installed));
    if without.is_empty() {
        return Vec::new();
    }
    restarting::listed(ctx)
        .await
        .into_iter()
        .filter(|service| without.contains(service))
        .collect()
}

/// Each service of `waiting` that waits for its guard, and each held back with one.
fn without(waiting: &[Waiting]) -> BTreeSet<String> {
    let mut without: BTreeSet<String> = BTreeSet::new();
    loop {
        let more: Vec<String> = waiting
            .iter()
            .filter(|one| !without.contains(&one.service))
            .filter(|one| {
                one.wants.iter().any(|want| match want {
                    Wanted::Guard { .. } => true,
                    Wanted::Service { service } | Wanted::Beside { service } => {
                        without.contains(service)
                    }
                    Wanted::Setting { .. } | Wanted::Secret { .. } => false,
                })
            })
            .map(|one| one.service.clone())
            .collect();
        if more.is_empty() {
            return without;
        }
        without.extend(more);
    }
}

/// Stop each running service of `installed` and the stack that has no guard to run behind,
/// said with how many downloads that interrupts: why, where one could not be stopped.
pub(crate) async fn stopped(ctx: &Ctx, installed: &[Installed]) -> Option<Unsettled> {
    let manifest = super::writing::stack_manifest(ctx).ok()?;
    let stopping = running(ctx, &manifest, installed).await;
    let why = halted(ctx, &stopping).await.err()?;
    Some(Unsettled {
        step: STEP.to_owned(),
        why: format!(
            "{} runs on with no one guard to run behind: {why}",
            stopping.join(", ")
        )
        .into(),
        remedy: Remedy::new("Stop the stack until there is one guard for it to run behind")
            .with_detail(format!("{} down", crate::PRODUCT)),
    })
}

/// Each running service an undo left with no guard to run behind that could not be stopped,
/// with why.
pub(crate) async fn left(ctx: &Ctx) -> Vec<Left> {
    let register = super::read_or_empty(ctx);
    stopped(ctx, register.installed())
        .await
        .into_iter()
        .map(|one| Left {
            target: one.step,
            because: one.why.why(),
        })
        .collect()
}

/// `stopping` stopped, said with how many downloads that interrupts; nothing where it names
/// none.
///
/// # Errors
///
/// Why not, where the engine would not stop them.
pub(super) async fn halted(ctx: &Ctx, stopping: &[String]) -> Result<(), String> {
    if stopping.is_empty() {
        return Ok(());
    }
    let named = stopping.join(", ");
    let said = format!("{named} stops until there is one guard for it to run behind");
    crate::app::engine::said_interrupting(ctx, &said, stopping).await;
    restarting::paused(ctx, stopping).await
}

/// Have `substitution` start each service that choosing as `chosen` does gives its guard
/// again and that a running form holds.
pub(crate) async fn freed(
    ctx: &Ctx,
    (manifest, register): (&Manifest, &Register),
    chosen: &Chosen,
    substitution: &mut Substitution,
) {
    let installed = register.installed();
    let before = run::waiting(ctx, manifest, installed);
    let after = run::waiting_chosen(ctx, manifest, installed, chosen);
    for service in guarded_again(ctx, (manifest, installed), &before, &after).await {
        if !substitution.starts.contains(&service) {
            substitution.starts.push(service);
        }
    }
}

/// Start each service of the stack and `after` that `before` held back for want of its guard,
/// that has one now and that a running form holds: why, where one did not come up.
pub(super) async fn returned(
    ctx: &Ctx,
    manifest: &Manifest,
    (before, after): (&[Waiting], &[Installed]),
) -> Option<Unsettled> {
    let now = run::waiting(ctx, manifest, after);
    let services = guarded_again(ctx, (manifest, after), before, &now).await;
    if services.is_empty() {
        return None;
    }
    let why = restarting::first_started(ctx, &services).await.0?;
    Some(Unsettled {
        step: STEP.to_owned(),
        why,
        remedy: Remedy::new("Start it").with_detail(restarting::starting(&services.join(" "))),
    })
}

/// Each service `before` held back for want of its guard that `after` no longer does and a
/// running form holds.
async fn guarded_again(
    ctx: &Ctx,
    (manifest, installed): (&Manifest, &[Installed]),
    before: &[Waiting],
    after: &[Waiting],
) -> Vec<String> {
    let freed = without(before)
        .into_iter()
        .filter(|service| after.iter().all(|one| one.service != *service))
        .collect();
    crate::settings::forming::parted(ctx, manifest, installed, freed)
        .await
        .0
}

#[cfg(test)]
mod tests;
