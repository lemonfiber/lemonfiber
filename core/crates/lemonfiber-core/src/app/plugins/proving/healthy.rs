//! What an install waits for before it asks a service it started anything: the health it
//! declares, the engine's word of its own check where a command tells it up, and, before a
//! first run through an adapter, the adapter's word that its upstream answers, as a
//! recording waits for each.

use std::time::SystemTime;

use crate::app::Ctx;
use crate::ports::docker::Health;
use crate::ports::http::{Method, Request};

/// Wait, until `deadline`, for the engine to say the check a command tells `placed` up by
/// passes, where it has one, then for the health path it declares to pass at `address`,
/// where it is placed and declares one.
pub(in crate::app::plugins) async fn passed(
    ctx: &Ctx,
    placed: Option<&crate::plugin::Placed>,
    address: &str,
    deadline: SystemTime,
) {
    if let Some(commanded) = placed.filter(|placed| placed.fields.checked.is_some()) {
        while ctx.seams.clock.now() < deadline && !checked_healthy(ctx, &commanded.service).await {
            tokio::time::sleep(super::POLL).await;
        }
    }
    let Some(path) = placed
        .and_then(|placed| placed.health.as_deref())
        .filter(|path| lemonfiber_plugin::refusing::carried::is_route(path))
    else {
        return;
    };
    let request = Request {
        method: Method::Get,
        url: format!("{address}{path}"),
        headers: Vec::new(),
        body: None,
        pinned: None,
        deadline: None,
    };
    while ctx.seams.clock.now() < deadline
        && !ctx
            .seams
            .http
            .send(&request)
            .await
            .is_ok_and(|answered| crate::plugin::health_passes(answered.status))
    {
        tokio::time::sleep(super::POLL).await;
    }
}

/// Whether the engine says the container of `service` passes its own check now.
async fn checked_healthy(ctx: &Ctx, service: &str) -> bool {
    ctx.seams
        .engine
        .list(&ctx.settings.project)
        .await
        .is_ok_and(|containers| {
            containers.iter().any(|container| {
                container.service == service && container.health == Health::Healthy
            })
        })
}

/// Wait, until `deadline`, for `adapter` to say the upstream it fronts answers, as a
/// recording waits before the first run it performs through that adapter.
pub(super) async fn upstream_answering(
    ctx: &Ctx,
    adapter: &lemonfiber_contract::Contracted,
    deadline: SystemTime,
) {
    while ctx.seams.clock.now() < deadline && !adapter.ready().await.is_ok_and(|ready| ready) {
        tokio::time::sleep(super::POLL).await;
    }
}

#[cfg(test)]
mod tests;
