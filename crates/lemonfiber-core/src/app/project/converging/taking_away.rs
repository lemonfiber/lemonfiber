//! Taking away the containers a start creates again, or having Compose create one again itself
//! where only that hands its volumes on.

use std::collections::{BTreeMap, BTreeSet};

use super::{Wanted, read};
use crate::app::Ctx;
use crate::app::project::handing::{aimed, obeyed};
use crate::error::Problem;
use crate::stack::compose::Action;

/// Take away the containers of `services`, which are to be created again, by running the
/// command `removing` builds: but where one has a volume nobody named that the project has no
/// directory for, Compose creates it again itself, with each service whose network it runs
/// inside that goes too or has no container, since only then the new container is handed the volume.
///
/// # Errors
///
/// Where Compose did not.
pub(in crate::app::project) async fn taken_away(
    ctx: &Ctx,
    services: &[String],
    removing: impl FnOnce(Vec<String>) -> Vec<String>,
) -> Result<(), Box<Problem>> {
    let mounts = |service: &str| {
        let own = crate::app::project::mounted(ctx, service);
        [own, crate::app::project::operators(ctx, service)].concat()
    };
    let keeping = crate::app::project::keeping(ctx, services, &mounts).await;
    let keeping = with_hosts(&read(ctx), keeping.into_iter().collect());
    let listed = ctx.seams.engine.list(&ctx.settings.project).await;
    let held = listed.unwrap_or_default();
    let missing = keeping
        .iter()
        .filter(|one| !services.contains(one) && !held.iter().any(|held| held.service == **one));
    let (mut renewed, removed): (Vec<String>, Vec<String>) = services
        .iter()
        .cloned()
        .partition(|service| keeping.contains(service));
    if !removed.is_empty() {
        obeyed(ctx, &removed, &removing(removed.clone())).await?;
    }
    if renewed.is_empty() {
        return Ok(());
    }
    renewed.extend(missing.cloned());
    let renewing = aimed(ctx, &renewed, &Action::Renew(renewed.clone()));
    obeyed(ctx, &renewed, &renewing).await
}

/// `services`, and each service whose network one of them runs inside.
fn with_hosts(
    wanted: &BTreeMap<String, Wanted>,
    mut services: BTreeSet<String>,
) -> BTreeSet<String> {
    let hosts: Vec<String> = services.iter().flat_map(|one| hosts(wanted, one)).collect();
    services.extend(hosts);
    services
}

/// Each service whose network `service` runs inside, the nearest first.
pub(super) fn hosts(wanted: &BTreeMap<String, Wanted>, service: &str) -> Vec<String> {
    let mut hosts: Vec<String> = Vec::new();
    let mut at = service;
    while let Some(host) = wanted.get(at).and_then(|one| one.inside.as_ref()) {
        if host == service || hosts.contains(host) {
            break;
        }
        hosts.push(host.clone());
        at = host;
    }
    hosts
}
