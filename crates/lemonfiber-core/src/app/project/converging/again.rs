//! What an act on a plugin starts again of the other services, told before it is agreed to.

use std::collections::BTreeSet;

use lemonfiber_ports::docker::Container;

use super::{Wanted, missing, moved, overlays, reached, unhanded, up, wanted, with_insiders};
use crate::app::Ctx;

/// What an act on a plugin does with the services of the project.
#[derive(Debug, Default)]
pub(crate) struct Act {
    /// The plugin's own services, with what is written beside them.
    pub(crate) own: Vec<String>,
    /// Those of them it starts.
    pub(crate) starting: Vec<String>,
    /// Those of the version it replaces, which it takes away.
    pub(crate) stopping: Vec<String>,
    /// The proxy, which it brings up to date with the ports the project publishes on it.
    pub(crate) proxy: Option<String>,
    /// Each service of the stack's own it moves onto its plugin, or brings to another copy.
    pub(crate) moving: Vec<String>,
    /// Each network it takes away and creates again, by the engine's name for it.
    pub(crate) recreated: Vec<String>,
}

/// Each running service that is not one of the plugin's own and that `act` stops and starts
/// again once `document` is the project: what its start reaches and creates again, each it moves
/// onto its plugin, the proxy where its entry changed, each guard and each fence that joins a
/// network it is not on or whose network is created again, and everything running inside the
/// network of one that goes.
pub(crate) async fn restarted_by(ctx: &Ctx, document: &str, act: &Act) -> Vec<String> {
    let Some(directory) = super::super::directory(ctx) else {
        return Vec::new();
    };
    let wanted = wanted(document, &overlays(ctx), &directory, &ctx.settings.project);
    let up = up(ctx).await;
    let starting: Vec<String> = with_insiders(&wanted, &up, act.starting.iter().cloned().collect())
        .into_iter()
        .collect();
    let reached = if starting.is_empty() {
        BTreeSet::new()
    } else {
        reached(&wanted, &starting)
    };
    let mut again = BTreeSet::new();
    for container in &up {
        let service = &container.service;
        let Some(one) = wanted.get(service) else {
            continue;
        };
        let within = reached.contains(service.as_str());
        let fronting = act.proxy.as_ref() == Some(service)
            && container
                .entry
                .as_ref()
                .is_some_and(|held| *held != one.digest);
        let displaced = container
            .networks
            .iter()
            .any(|network| act.recreated.contains(network));
        if act.stopping.contains(service)
            || act.moving.contains(service)
            || fronting
            || rejoins(container, one, displaced)
            || (within
                && (displaced
                    || container.entry.as_deref() != Some(one.digest.as_str())
                    || moved(ctx, container, one).await))
        {
            again.insert(service.clone());
        }
    }
    with_insiders(&wanted, &up, again)
        .into_iter()
        .filter(|service| !act.own.contains(service) && !act.stopping.contains(service))
        .collect()
}

/// Whether `container` is created again to join a network `one` wants, or one created again
/// where it is `displaced`: a guard, or a fence created handed something else.
fn rejoins(container: &Container, one: &Wanted, displaced: bool) -> bool {
    (one.walled && (displaced || missing(container, one)))
        || (one.handed && (displaced || unhanded(container, one, &[])))
}
