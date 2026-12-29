//! A mark on a service an act left running after a proof owed it did not hold, made that of
//! a service stopped again once a stop finds it stopped.

use crate::plugin::Installed;
use crate::ports::docker::Lifecycle;

use super::super::Ctx;

/// Each mark of a service left running that the container engine now reports with no
/// container running, made that of a service stopped again with the proofs it named, and
/// kept. Asks the engine only where a mark of a service left running stands; a record or an
/// engine that cannot be read, or a record that cannot be written, leaves every mark as it
/// was.
pub(crate) async fn stopped(ctx: &Ctx) {
    let Ok(mut register) = super::read(ctx) else {
        return;
    };
    let left: Vec<String> = register
        .installed()
        .iter()
        .flat_map(Installed::left_running)
        .collect();
    if left.is_empty() {
        return;
    }
    let Ok(containers) = ctx.seams.engine.list(&ctx.settings.project).await else {
        return;
    };
    let stopped: Vec<String> = left
        .into_iter()
        .filter(|service| {
            !containers.iter().any(|container| {
                &container.service == service
                    && matches!(
                        container.lifecycle,
                        Lifecycle::Running | Lifecycle::Restarting | Lifecycle::Paused
                    )
            })
        })
        .collect();
    let plugins: Vec<String> = register
        .installed()
        .iter()
        .map(|one| one.plugin.clone())
        .collect();
    let mut changed = false;
    for plugin in &plugins {
        register.changing(plugin, |one| changed |= one.stopped_again(&stopped));
    }
    if changed {
        let _ = super::super::record::keep(super::kept_at(ctx).as_deref(), &register);
    }
}
