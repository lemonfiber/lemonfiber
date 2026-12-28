//! The services running inside the network of another.

use std::collections::BTreeSet;

use super::{read, running, up, with_insiders};
use crate::app::Ctx;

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

/// `services`, and every other service running now inside the network of one of them, whether
/// or not that one runs itself.
pub(crate) async fn with_running_insiders(ctx: &Ctx, services: &[String]) -> Vec<String> {
    let wanted = read(ctx);
    let hosts = wanted.values().filter_map(|one| one.inside.as_ref());
    if !hosts.into_iter().any(|host| services.contains(host)) {
        return services.to_vec();
    }
    let up = up(ctx).await;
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
