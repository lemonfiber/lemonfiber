//! The services running inside the network of another.

use std::collections::{BTreeMap, BTreeSet};

use super::staying::copied;
use super::{Wanted, read, running, with_insiders};
use crate::app::Ctx;
use crate::model::CarriedOver;

/// Each of `services` running now, and every service running inside the network of one of
/// them: what stops where they stop, and starts where they start again.
///
/// # Errors
///
/// Why what runs could not be read.
pub(crate) async fn running_with_insiders(
    ctx: &Ctx,
    services: &[String],
) -> Result<Vec<String>, String> {
    let up: Vec<_> = ctx
        .seams
        .engine
        .list(&ctx.settings.project)
        .await
        .map_err(|why| crate::settings::unread(&why))?
        .into_iter()
        .filter(running)
        .collect();
    let named = up
        .iter()
        .map(|container| container.service.clone())
        .filter(|service| services.contains(service))
        .collect();
    Ok(with_insiders(&read(ctx), &up, named).into_iter().collect())
}

/// Carry over what each service running now inside the network of one of `hosts` keeps in
/// volumes nobody named, before the containers of `hosts` go: each of those services is noted
/// as one to start again with them.
///
/// Where one is written to run there and the engine does not say what runs, none of `hosts` may
/// go: each is named as refused.
pub(crate) async fn insiders_carried(ctx: &Ctx, hosts: &[String]) -> CarriedOver {
    if !houses(&read(ctx), hosts) {
        return CarriedOver::default();
    }
    if let Err(failure) = ctx.seams.engine.list(&ctx.settings.project).await {
        return super::super::carrying::unasked(hosts, &failure);
    }
    let mut beside = with_running_insiders(ctx, hosts).await;
    beside.retain(|service| !hosts.contains(service));
    if beside.is_empty() {
        return CarriedOver::default();
    }
    ctx.carrying.ran_beside(&beside);
    copied(ctx, &read(ctx), (&beside, &[])).await
}

/// Whether the project as written runs a service inside the network of one of `services`.
fn houses(wanted: &BTreeMap<String, Wanted>, services: &[String]) -> bool {
    let mut hosts = wanted.values().filter_map(|one| one.inside.as_ref());
    hosts.any(|host| services.contains(host))
}

/// `services`, and every other service running now inside the network of one of them, or that
/// ran there until this act copied its files, whether or not that one runs itself.
pub(crate) async fn with_running_insiders(ctx: &Ctx, services: &[String]) -> Vec<String> {
    let wanted = read(ctx);
    if !houses(&wanted, services) {
        return services.to_vec();
    }
    let copied = ctx.carrying.beside();
    let listed = ctx.seams.engine.list(&ctx.settings.project).await;
    let up: Vec<_> = listed
        .unwrap_or_default()
        .into_iter()
        .filter(|one| running(one) || copied.contains(&one.service))
        .collect();
    let named = services.iter().cloned().collect();
    let mut all = services.to_vec();
    all.extend(
        with_insiders(&wanted, &up, named)
            .into_iter()
            .filter(|service| !services.contains(service)),
    );
    all
}

/// One service the project as written runs inside another's network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::app::project) struct Placing {
    /// The service.
    pub(in crate::app::project) service: String,
    /// The service it is written inside.
    pub(in crate::app::project) host: String,
    /// The service at the end of each it is inside in turn, which holds the network.
    pub(in crate::app::project) root: String,
}

/// Each service the project as written runs inside another's network.
pub(in crate::app::project) fn placed_inside(ctx: &Ctx) -> Vec<Placing> {
    let wanted = read(ctx);
    wanted
        .iter()
        .filter_map(|(service, one)| {
            let host = one.inside.clone()?;
            let mut seen = BTreeSet::from([service.clone()]);
            let mut root = host.clone();
            while let Some(next) = wanted.get(&root).and_then(|one| one.inside.clone()) {
                if !seen.insert(root.clone()) {
                    return None;
                }
                root = next;
            }
            Some(Placing {
                service: service.clone(),
                host,
                root,
            })
        })
        .collect()
}
