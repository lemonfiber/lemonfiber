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

use lemonfiber_contract::capabilities::invite::decline as contract;
use lemonfiber_sidecar::TokenHash;

use super::Ctx;
use crate::app::invite::declining;
use crate::app::keys_handed::{self, Stands};
use crate::app::targets::MediaServer;
use crate::app_keys::DECLINE_APP;
use crate::ports::service::{ActedOn, AppKeys, Declining, Failure, LocksOf};
use crate::seed::{State, Wiring};

/// What the report calls this connection, for the media server `server`.
fn connection(server: &MediaServer) -> String {
    connected(server.name())
}

/// The same, for the media server called `name`.
fn connected(name: &str) -> String {
    format!("The decline service's own {name} key")
}

/// Hold the decline service to one key of its own, in the server that holds the household's
/// accounts — or, where the stack no longer runs the service, to none. Where the household
/// moved, the service is told which server it acts on now, and its key is taken off the one it
/// left. Where that server keeps it or cannot be asked, that is said under its own name.
pub(super) async fn seed_decline_key(
    ctx: &Ctx,
    services: &[lemonfiber_manifest::Service],
    fillers: &crate::wiring::Fillers,
) -> Vec<Wiring> {
    let Some(server) = &crate::app::targets::declined_server(fillers) else {
        return Vec::new();
    };
    let declining = declining::service(services).is_some();
    let held = held_here(ctx, services, fillers, server).await;
    let stands = held.as_ref().map_or(!declining, |one| {
        matches!(one.state, State::Wired | State::AlreadyWired)
    });
    let mut wirings: Vec<Wiring> = held.into_iter().collect();
    if stands && !ctx.dry_run {
        wirings.extend(left(ctx, fillers, (server, declining)).await);
    }
    wirings
}

/// What became of the service's key in `server`, the one it acts on now, or nothing where there
/// is nothing to say of it.
async fn held_here(
    ctx: &Ctx,
    services: &[lemonfiber_manifest::Service],
    fillers: &crate::wiring::Fillers,
    server: &MediaServer,
) -> Option<Wiring> {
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
    let filed = client.filed_as(DECLINE_APP).await;
    // A stack that does not run the service asked for nothing here: a key list that
    // could not be read is left for the next run to retire from, not reported.
    if !declining {
        return super::minted::retired(
            ctx,
            client.as_ref(),
            DECLINE_APP,
            &connection(server),
            &filed.ok()?,
        )
        .await;
    }
    let filed = match filed {
        Ok(filed) => filed,
        Err(failure) => return Some(settled(server, crate::seed::unreached(&failure))),
    };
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
    let filler = fillers
        .filling(contract::CAPABILITY)
        .map(|(filler, _)| filler);
    let acts_on = if filler.is_some_and(declining::from_before_links) {
        None
    } else {
        let locks =
            (!filler.is_some_and(declining::from_before_whose)).then_some(LocksOf::Everybody);
        acted_on(server, client.as_ref(), locks).await
    };
    let held = decline.held().await.ok().flatten();
    let pinned = held
        .as_ref()
        .is_some_and(|held| held.pins == pins && (acts_on.is_none() || held.server == acts_on));
    let handing = &Handing {
        ctx,
        server,
        decline: decline.as_ref(),
        pins,
        acts_on,
    };
    let state = match held.and_then(|held| named_by(&filed, &held.key)) {
        Some(key) if pinned => kept(ctx, client.as_ref(), &filed, &key).await,
        Some(_) if ctx.dry_run => State::WouldWire {
            yours: None,
            ours: Some(handing.pins.join(", ")),
        },
        Some(key) => repinned(client.as_ref(), &filed, handing, &key).await,
        None if ctx.dry_run => return Some(would_mint(server)),
        None => minted(client.as_ref(), &filed, handing).await,
    };
    let stands = matches!(state, State::Wired | State::AlreadyWired) && !ctx.dry_run;
    let mut wiring = settled(server, state);
    if stands {
        noted(ctx, server, decline.as_ref(), &mut wiring).await;
    }
    Some(wiring)
}

/// Write down that `server` holds the key the service holds now, and say on `wiring` where that
/// could not be written.
async fn noted(ctx: &Ctx, server: &MediaServer, decline: &dyn Declining, wiring: &mut Wiring) {
    let Ok(Some(held)) = decline.held().await else {
        wiring.escalate(
            "The decline service does not say which key it holds now, so an earlier one may be \
             kept on record as well."
                .to_owned(),
            "Run lemonfiber seed again once it answers.".to_owned(),
        );
        return;
    };
    if let Err(problem) = keys_handed::noted(ctx, server, &held.key) {
        wiring.escalate(
            format!(
                "Where this key is held could not be written down: {}",
                problem.summary
            ),
            "Put that right, then run lemonfiber seed again.".to_owned(),
        );
    }
}

/// The decline service, with everything it is handed beside a key.
struct Handing<'h> {
    /// What it runs in.
    ctx: &'h Ctx,
    /// The media server the key is for.
    server: &'h MediaServer,
    /// The service.
    decline: &'h dyn Declining,
    /// The certificates the media server's internal TLS port presents now, by their SHA-256.
    pins: Vec<String>,
    /// The server it acts on, where that server says at which port it is reached and the service
    /// can be told.
    acts_on: Option<ActedOn>,
}

impl Handing<'_> {
    /// Write down where `key` is held, before it is handed over.
    fn written(&self, key: &str) -> Result<(), String> {
        let hash = TokenHash::of(key.trim());
        keys_handed::added(self.ctx, self.server, hash.as_str()).map_err(|problem| {
            format!(
                "it was not handed over, because where it is held could not be written down: {}",
                problem.summary
            )
        })
    }

    /// Hand the service `key`.
    async fn hold(&self, key: &str) -> Result<(), Failure> {
        let acts_on = self.acts_on.clone();
        self.decline.hold(key, &self.pins, acts_on).await
    }
}

/// `server` as the decline service is told of it: the API it answers in and the address of its
/// internal TLS port, where it names both, with whose `locks` it may take over there where it can
/// be told.
async fn acted_on(
    server: &MediaServer,
    client: &dyn lemonfiber_contract::capabilities::media::serve::Fills,
    locks: Option<LocksOf>,
) -> Option<ActedOn> {
    let pairing = server.pairing.as_ref()?;
    let port = client.declared().await.ok()?.ports.internal_tls?;
    Some(ActedOn {
        native: pairing.protocol.0.clone(),
        address: pairing.at.encrypted_at(port),
        locks,
    })
}

/// Take the service's key off every media server but `server`, whose own was seen to already, and
/// answer with each where that is not known to be done, under that server's own name. Where the
/// stack is not `declining` any more, what was handed out at `server` counts as left too.
async fn left(
    ctx: &Ctx,
    fillers: &crate::wiring::Fillers,
    (server, declining): (&MediaServer, bool),
) -> Vec<Wiring> {
    let in_use = declining.then_some(server);
    let mut wirings: Vec<Wiring> = Vec::new();
    let mut unread = Vec::new();
    for server in crate::app::targets::declined_before(fillers, Some(server)) {
        let Some(client) = server.administering(ctx).await else {
            continue;
        };
        let filed = match client.filed_as(DECLINE_APP).await {
            Ok(filed) => filed,
            Err(failure) => {
                unread.push(Wiring::settled(
                    connected(server.name()),
                    crate::seed::unreached(&failure),
                ));
                continue;
            }
        };
        if let Err(failure) = super::minted::revoked(client.as_ref(), &filed).await {
            wirings.push(kept_there(server.name(), failure.to_string()));
        }
    }
    for one in keys_handed::on_record(ctx).unwrap_or_default() {
        if in_use.is_some_and(|now| now.id() == one.server) {
            continue;
        }
        match keys_handed::stands(ctx, fillers, &one, in_use).await {
            Stands::Gone => {
                let _ = keys_handed::forgotten(ctx, &one.server);
            }
            Stands::Left(why) => {
                let said = connected(&one.name);
                if !wirings
                    .iter()
                    .any(|wiring: &Wiring| wiring.connection == said)
                {
                    wirings.push(kept_there(&one.name, why));
                }
            }
        }
    }
    for one in unread {
        if wirings
            .iter()
            .all(|wiring| wiring.connection != one.connection)
        {
            wirings.push(one);
        }
    }
    wirings
}

/// The key left at the server called `name`, as `why` says.
fn kept_there(name: &str, why: String) -> Wiring {
    let mut wiring = Wiring::settled(connected(name), State::Failed { detail: why });
    wiring.escalate(
        format!(
            "The key the decline service had at {name} may still work there, for whoever holds it."
        ),
        format!("{}.", keys_handed::by_hand(name)),
    );
    wiring
}

/// Hand the decline service the key it holds again with everything else it is handed as it
/// stands now, then revoke whatever else is filed beside it.
async fn repinned(
    client: &dyn AppKeys,
    filed: &[String],
    handing: &Handing<'_>,
    key: &str,
) -> State {
    if let Err(detail) = handing.written(key) {
        return State::Failed { detail };
    }
    if let Err(failure) = handing.hold(key).await {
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

/// Mint a key, hand it to the decline service, and only then revoke what it replaces.
///
/// A key the service would not take is revoked again at once: one nothing holds is not
/// left on the server for the next run to find.
async fn minted(client: &dyn AppKeys, filed: &[String], handing: &Handing<'_>) -> State {
    let key = match super::minted::mint(client, DECLINE_APP).await {
        Ok(key) => key,
        Err(state) => return state,
    };
    if let Err(detail) = handing.written(&key) {
        let _ = client.revoke(&key).await;
        return State::Failed { detail };
    }
    if let Err(failure) = handing.hold(&key).await {
        let _ = client.revoke(&key).await;
        return State::Failed {
            detail: format!(
                "the decline service would not take the key, so it was revoked again: {failure}"
            ),
        };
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
