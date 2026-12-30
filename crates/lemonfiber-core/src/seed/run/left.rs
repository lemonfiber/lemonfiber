//! The media servers installed here that the household does not watch on: no key filed there
//! for the request gate or the request service still opens one.
//!
//! Asked on every seed, so a server that could not be asked as the household left it, being
//! stopped, is settled by the first that can ask it again.

use std::sync::Arc;

use lemonfiber_contract::capabilities::media::serve;

use super::{minted, Ctx};
use crate::app::targets::MediaServer;
use crate::app_keys::GATE_APP;
use crate::ports::service::Requests;
use crate::seed::{State, Wiring};
use crate::wiring::Fillers;

/// Every media server among `fillers` but `server`.
pub(super) fn others(fillers: &Fillers, server: &MediaServer) -> Vec<MediaServer> {
    fillers
        .services()
        .filter_map(|filler| MediaServer::at(fillers, filler))
        .filter(|other| other.id() != server.id())
        .collect()
}

/// Revoke, at each media server but `server`, every key filed under the gate's name and the
/// name `requests` files its own under. One that cannot be asked is named where the
/// household `moved` on this run.
pub(super) async fn seed_keys_left(
    ctx: &Ctx,
    fillers: &Fillers,
    server: &MediaServer,
    requests: &dyn Requests,
    moved: bool,
) -> Vec<Wiring> {
    let others = others(fillers, server);
    if others.is_empty() {
        return Vec::new();
    }
    let mut names = vec![GATE_APP.to_owned()];
    names.extend(
        requests
            .minted_as()
            .await
            .ok()
            .filter(|name| !name.trim().is_empty() && !crate::app_keys::is_ours(name)),
    );
    let mut wirings = Vec::new();
    for other in &others {
        let state = match filed(ctx, other, &names).await {
            Some((_, keys)) if keys.is_empty() => continue,
            Some((_, keys)) if ctx.dry_run => State::WouldWire {
                yours: Some(minted::count(&names.join(" or "), keys.len())),
                ours: Some("none".to_owned()),
            },
            Some((client, keys)) => minted::revoking(client.as_ref(), &keys).await,
            None if moved => unasked(ctx, other, &names.join(" or ")).await,
            None => continue,
        };
        wirings.push(Wiring::settled(
            format!("Keys left in {}", other.name()),
            state,
        ));
    }
    wirings
}

/// `server` as its administrator, and every key it files under one of `names`; nothing where
/// it cannot be asked.
async fn filed(
    ctx: &Ctx,
    server: &MediaServer,
    names: &[String],
) -> Option<(Arc<dyn serve::Fills>, Vec<String>)> {
    let client = server.administering(ctx).await?;
    let mut keys = Vec::new();
    for name in names {
        keys.extend(client.filed_as(name).await.ok()?);
    }
    Some((client, keys))
}

/// What is said of `server`, which cannot be asked for the keys filed as `names`: left off where
/// the engine says it does not run, since no seed changes that, and skipped otherwise.
async fn unasked(ctx: &Ctx, server: &MediaServer, names: &str) -> State {
    let reason = format!(
        "{name} cannot be asked now, so any key filed there as {names} opens it again once it \
         runs. The first seed that can ask it revokes them, or delete them in {name} itself, \
         under its API keys",
        name = server.name(),
    );
    match crate::app::engine::Containers::listed(ctx).await {
        Ok(now) if !now.live(server.id()) => State::LeftOff { reason },
        _ => State::Skipped { reason },
    }
}
