//! Of the services an act releases, each a running form holds, which the act starts, and
//! each none holds, which the next start of a form holding it starts.

use std::collections::BTreeSet;

use lemonfiber_bundled::PINNED;
use lemonfiber_manifest::Manifest;

use crate::app::plugins::moving_in::{uninstalled, Ran};
use crate::app::Ctx;
use crate::plugin::Installed;

/// `released` parted into each a running form holds and each none does. A form runs where
/// something of the project runs and the stack was not stopped since its last `up`, and it
/// holds a service whose profile that `up`'s plan holds and that is no part a start offers
/// to install.
pub(super) async fn parted(
    ctx: &Ctx,
    manifest: &Manifest,
    installed: &[Installed],
    released: Vec<String>,
) -> (Vec<String>, Vec<String>) {
    if released.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let profiles = running(ctx).await;
    let ran = Ran::here(ctx).await;
    let offered: Vec<&str> = uninstalled(PINNED, installed)
        .into_iter()
        .map(|one| one.first_party.plugin)
        .filter(|plugin| !ran.has_run(plugin))
        .collect();
    released.into_iter().partition(|service| {
        !offered.contains(&service.as_str())
            && crate::project::profile_of(manifest, installed, service)
                .is_some_and(|profile| profiles.contains(&profile))
    })
}

/// The profiles of the forms the stack's last `up` named, with the plugins joining them,
/// where it was not stopped since and something of the project runs; none otherwise.
async fn running(ctx: &Ctx) -> BTreeSet<String> {
    let returning = crate::autostart::run::load(ctx);
    if returning.halted() || super::restarting::listed(ctx).await.is_empty() {
        return BTreeSet::new();
    }
    crate::app::engine::resolved(ctx, returning.last_run())
        .map(|(_, plan)| plan.profiles)
        .unwrap_or_default()
}
