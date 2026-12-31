//! The decline service's own media server key: minted for it alone, and handed over
//! through `invite.decline`.
//!
//! The service switches off an invitation the invitee refuses, which on the media server
//! is an administrator's act on every supported line — and no credential narrower than an
//! API key, which administers the whole server, can do it. So the key is the service's
//! and nothing else's: filed under its own name, so the server's key list says what holds
//! it, and handed to the service over its contract rather than through its environment,
//! which `docker compose config` and `docker inspect` print.
//!
//! **The service is what holds the key.** A key filed under the service's name whose
//! SHA-256 the service does not answer is one nothing holds — left by a run interrupted
//! between minting and handing it over, or by a stack that no longer runs the service —
//! and is revoked, because a credential that administers the server and serves nobody is
//! all risk.

use lemonfiber_sidecar::TokenHash;

use super::Ctx;
use crate::app::invite::declining;
use crate::app::keeping_out::turn::{turn, Turn};
use crate::app::keeping_out::{remembered, New};
use crate::app::targets::MediaServer;
use crate::app_keys::{withdrawn, DECLINE_APP};
use crate::ports::service::{AppKeys, Declining};
use crate::seed::{State, Wiring};

/// What the report calls this connection, for the media server `server`.
fn connection(server: &MediaServer) -> String {
    format!("The decline service's own {} key", server.name())
}

/// Hold the decline service to one key of its own, in the server its link by name
/// reaches — or, where the stack no longer runs the service, to none.
pub(super) async fn seed_decline_key(
    ctx: &Ctx,
    services: &[lemonfiber_manifest::Service],
    fillers: &crate::wiring::Fillers,
) -> Option<Wiring> {
    let server = &crate::app::targets::declined_server(fillers)?;
    let declining = declining::service(services).is_some();
    // Minted with the administrator's session, which lemonfiber holds only on a server
    // it set up. A rehearsal before the first run finds none recorded, because the
    // identity step mints it, and so finds no key on the server either — where the
    // server the decline service acts on is the one the identity step sets up.
    let Some(client) = server.administering(ctx).await else {
        let minting = MediaServer::of(fillers)
            .is_some_and(|identity| identity.id() == server.id() && identity.would_mint(ctx));
        return (declining && minting).then(|| would_mint(server));
    };
    let turn = match turn(ctx).await {
        Ok(turn) => turn,
        Err(reason) => return Some(settled(server, State::Skipped { reason })),
    };
    let filed = client.filed_as(DECLINE_APP).await;
    // A stack that does not run the service asked for nothing here: a key list that
    // could not be read is left for the next run to retire from, not reported.
    if !declining {
        return super::minted::retired(
            ctx,
            client.as_ref(),
            (server, DECLINE_APP),
            &connection(server),
            &filed.ok()?,
        )
        .await;
    }
    let filed = match filed {
        Ok(filed) => filed,
        Err(failure) => return Some(settled(server, crate::seed::unreached(&failure))),
    };
    if let Err(detail) = remembered(ctx, server, DECLINE_APP, &filed) {
        return Some(settled(server, State::Failed { detail }));
    }
    if !declining::may_hold(fillers, &server.filler) {
        return Some(settled(
            server,
            State::Skipped {
                reason: "the service filling invite.decline is not one the media server's key \
                         may be handed to, so it is handed none"
                    .to_owned(),
            },
        ));
    }
    let Some(decline) = declining::asked(ctx, fillers).await else {
        return Some(settled(
            server,
            State::Skipped {
                reason: "the decline service cannot be asked over its contract, so it is \
                         handed no key"
                    .to_owned(),
            },
        ));
    };
    let pins = match super::encrypting::pins(ctx, server) {
        Ok(pins) => pins,
        Err(detail) => return Some(settled(server, State::Failed { detail })),
    };
    let held = decline.held().await.ok().flatten();
    let pinned = held.as_ref().is_some_and(|held| held.pins == pins);
    let state = match held.and_then(|held| named_by(&filed, &held.key)) {
        Some(key) if pinned => kept(ctx, client.as_ref(), &filed, &key).await,
        Some(_) if ctx.dry_run => State::WouldWire {
            yours: None,
            ours: Some(pins.join(", ")),
        },
        Some(key) => repinned(client.as_ref(), &filed, decline.as_ref(), &key, &pins).await,
        None if ctx.dry_run => return Some(would_mint(server)),
        None => {
            minted(
                (ctx, fillers, &turn),
                (server, client.as_ref()),
                &filed,
                decline.as_ref(),
                &pins,
            )
            .await
        }
    };
    Some(settled(server, state))
}

/// Hand the decline service the key it holds again with `pins`, the certificates the media
/// server's internal TLS port presents now, then revoke whatever else is filed beside it.
async fn repinned(
    client: &dyn AppKeys,
    filed: &[String],
    decline: &dyn Declining,
    key: &str,
    pins: &[String],
) -> State {
    if let Err(failure) = decline.hold(key, pins, None).await {
        return crate::seed::unreached(&failure);
    }
    let others: Vec<&String> = filed.iter().filter(|one| *one != key).collect();
    super::minted::revoking(client, others).await
}

/// The key filed under the service's name whose SHA-256 is `hash`, where one is.
pub(crate) fn named_by(filed: &[String], hash: &str) -> Option<String> {
    filed
        .iter()
        .find(|one| TokenHash::of(one.trim()).as_str() == hash)
        .cloned()
}

/// The key the service holds is one the media server holds: revoke whatever else is
/// filed beside it.
async fn kept(ctx: &Ctx, client: &dyn AppKeys, filed: &[String], key: &str) -> State {
    let others: Vec<&String> = filed.iter().filter(|one| *one != key).collect();
    if others.is_empty() {
        return State::AlreadyWired;
    }
    if ctx.dry_run {
        return State::WouldWire {
            yours: Some(count(others.len())),
            ours: Some(count(1)),
        };
    }
    super::minted::revoking(client, others).await
}

/// Mint a key, have the stream guard refuse it, hand it to the decline service, and only
/// then revoke what it replaces.
///
/// A key the guard could not be told of, or the service would not take, is revoked again at
/// once: one nothing holds is not left on the server for the next run to find.
async fn minted(
    (ctx, fillers, turn): (&Ctx, &crate::wiring::Fillers, &Turn),
    (server, client): (&MediaServer, &dyn AppKeys),
    filed: &[String],
    decline: &dyn Declining,
    pins: &[String],
) -> State {
    let key = match super::minted::mint(client, DECLINE_APP).await {
        Ok(key) => key,
        Err(state) => return state,
    };
    let new = New {
        app: DECLINE_APP,
        server,
        key: &key,
    };
    if let Err(detail) = super::minted::kept_out(ctx, fillers, &new, turn).await {
        let detail = withdrawn(client, &key, &detail).await;
        return State::Failed { detail };
    }
    if let Err(failure) = decline.hold(&key, pins, None).await {
        let why = format!("the decline service would not take the new key: {failure}");
        let detail = withdrawn(client, &key, &why).await;
        return State::Failed { detail };
    }
    super::minted::revoking(client, filed).await
}

/// What a rehearsal says where a real run would mint the key: nothing of the value,
/// which would not exist yet.
fn would_mint(server: &MediaServer) -> Wiring {
    settled(
        server,
        State::WouldWire {
            yours: None,
            ours: None,
        },
    )
}

/// How many keys are filed under the service's name, said as a reader would.
fn count(keys: usize) -> String {
    super::minted::count(DECLINE_APP, keys)
}

/// This connection to `server`, resting in `state`.
fn settled(server: &MediaServer, state: State) -> Wiring {
    Wiring::settled(connection(server), state)
}
