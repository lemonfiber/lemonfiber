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
use crate::baseline::Baseline;
use crate::ports::service::Requests;
use crate::seed::{State, Wiring};
use crate::wiring::Fillers;

mod known;

use known::Left;
pub(crate) use known::{brought_up, Known};

/// Every media server among `fillers` but `server`.
pub(super) fn others(fillers: &Fillers, server: &MediaServer) -> Vec<MediaServer> {
    fillers
        .services()
        .filter_map(|filler| MediaServer::at(fillers, filler))
        .filter(|other| other.id() != server.id())
        .collect()
}

/// Revoke, at each media server but `server`, every key filed under the gate's name and the
/// name `requests` files its own under, or `baseline` records one left there under. One that
/// cannot be asked is named where the household `moved` on this run. A server is recorded in
/// `baseline` from when a key may be left there until none is known to be.
pub(super) async fn seed_keys_left(
    ctx: &Ctx,
    fillers: &Fillers,
    server: &MediaServer,
    requests: &dyn Requests,
    (moved, baseline): (bool, &mut Baseline),
) -> Vec<Wiring> {
    if !ctx.dry_run {
        Left::none(baseline, server.id());
    }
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
        let left = Left::at(baseline, other.id()).beside(other.name(), &names);
        let names = left.names();
        let state = match filed(ctx, other, names).await {
            Some((_, keys)) if keys.is_empty() => {
                if !ctx.dry_run {
                    Left::none(baseline, other.id());
                }
                continue;
            }
            Some((_, keys)) if ctx.dry_run => State::WouldWire {
                yours: Some(minted::count(&names.join(" or "), keys.len())),
                ours: Some("none".to_owned()),
            },
            Some((client, keys)) => {
                let state = minted::revoking(client.as_ref(), &keys).await;
                if state == State::Wired {
                    Left::none(baseline, other.id());
                } else {
                    left.recorded(baseline, other.id(), ctx.stamp());
                }
                state
            }
            None if moved => {
                if !ctx.dry_run {
                    left.recorded(baseline, other.id(), ctx.stamp());
                }
                unasked(ctx, other, &names.join(" or ")).await
            }
            None => continue,
        };
        wirings.push(Wiring::settled(called(other.name()), state));
    }
    wirings
}

/// What the keys left at the media server called `server` are reported as.
fn called(server: &str) -> String {
    format!("Keys left in {server}")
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
