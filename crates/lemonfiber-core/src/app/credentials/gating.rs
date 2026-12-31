//! The request gate's own media server key, as the inventory lists it, prints it and
//! replaces it.
//!
//! It is held by the gate on its media server route, and asked of it only over
//! `request.gate`: the gate answers the key's SHA-256 alone, and the key itself is the
//! core's own copy, the one filed under the gate's name in the media server that hashes to
//! it.
//!
//! **A replacement keeps a working key at every moment.** A new key is minted, named to the
//! stream guard as one it refuses, handed to the gate with every route it admits, proven by
//! the SHA-256 the gate answers and against the media server, and only then is the old one
//! revoked. Where any step fails the new key
//! is revoked and the old routes handed back. A revocation of the old key that the media
//! server refuses leaves it filed under the gate's name and held by nothing, which the next
//! seed revokes.

use std::sync::Arc;

use lemonfiber_manifest::Service;

use super::declining::{NO_ADMINISTRATOR, UNTAKEN};
use super::rotating::{finished, landed, said, unproven, would_rotate};
use crate::app::gating;
use crate::app::keeping_out::{kept_out, remembered, turn::turn, New};
use crate::app::targets::MediaServer;
use crate::app::Ctx;
use crate::app_keys::{withdrawn, GATE_APP};
use crate::credential::{Held, Origin, Rotation, State};
use crate::ports::digest::sha256;
use crate::ports::service::{Admitted, AppKeys, Gated, Gating, Target};
use crate::wiring::Fillers;

/// What the key is recorded as.
pub(crate) const SETTING: &str = "request-gate/upstreams.json#jellyfin";

/// What the inventory calls it.
const NAME: &str = "Jellyfin request-gate key";

/// Where it lives.
const LOCATION: &str = "held by the request gate on its media server route";

/// The one thing that authenticates with it.
const CONSUMER: &str =
    "the request gate, which reads the media server's libraries and members for the request service";

/// What is said where the key is not there.
const ABSENT: &str = "The media server's request-gate key is not there yet, so the request \
                      gate cannot read the media server for the request service. Run \
                      lemonfiber seed.";

/// Why there is no key to replace.
const UNREPLACEABLE: &str = "the request gate did not answer presenting a key the media server \
                             lists, so there is nothing to replace and nothing was minted; run \
                             lemonfiber seed";

/// What is said where the gate cannot be asked, or may not be handed the key.
const UNASKED: &str = "the request gate cannot be asked over its contract, or is not one the \
                       media server's key may be handed to, so nothing was minted";

/// What a rehearsal says a replacement would take.
const ROTATING: &str = "a real run would mint a new key on the media server, hand it to the \
                        request gate with every route it admits, prove the gate holds it and \
                        the media server takes it, and only then revoke the old one. Nothing \
                        was minted here, and nothing was handed over.";

/// What a landed replacement says.
const LANDED: &str = "The media server took the new key, and the request gate holds it";

/// Why a new key was revoked before it was ever used.
const UNWRITTEN: &str = "the new key could not be handed to the request gate";

/// Why a new key was revoked once the gate did not answer holding it.
const UNHELD: &str = "the request gate did not answer holding the new key";

/// Why neither key was revoked where the gate did not answer presenting the old one again.
const EITHER: &str = "the new key could not be proven, and the request gate did not answer \
                      presenting the old one again, so neither was taken away on the media \
                      server: whichever of the two it presents is still listed there. Once the \
                      gate answers, rotate this key again, which takes away every key it does \
                      not present";

/// The key's line in the inventory, where the stack runs the gate beside a media server
/// it answers for: there where the gate answers presenting one on its media server route.
///
/// Read off the gate alone, so listing what the stack holds asks the media server nothing;
/// the key itself is only read where the operator asks to see it.
pub(super) async fn held(ctx: &Ctx, services: &[Service], fillers: &Fillers) -> Option<Held> {
    gating::service(services)?;
    MediaServer::of(fillers).filter(MediaServer::gates)?;
    let gate = gating::asked(ctx, fillers).await;
    let presented = match gate {
        Some(gate) => gate.admitted().await.is_ok_and(|admitted| {
            admitted
                .iter()
                .any(|route| gating::media_pins(&route.target).is_some())
        }),
        None => false,
    };
    Some(Held {
        name: NAME.to_owned(),
        setting: SETTING.to_owned(),
        consumers: vec![CONSUMER.to_owned()],
        location: LOCATION.to_owned(),
        origin: Origin::Lemonfiber,
        from: crate::origin::Origin::Bundled,
        state: if presented {
            State::Active
        } else {
            State::Absent
        },
        fingerprint: None,
        advisory: (!presented).then(|| ABSENT.to_owned()),
    })
}

/// The core's own copy of the key the gate presents to the media server.
pub(super) async fn value(ctx: &Ctx, fillers: &Fillers) -> Option<String> {
    let gate = gating::asked(ctx, fillers).await?;
    let admitted = gate.admitted().await.ok()?;
    let client = MediaServer::of(fillers)?.administering(ctx).await?;
    let filed = client.filed_as(GATE_APP).await.ok()?;
    crate::seed::run::gate::held(&admitted, &filed)
}

/// Replace the key, keeping a working one at every moment.
pub(super) async fn rotate(ctx: &Ctx, held: &Held, fillers: &Fillers) -> Rotation {
    let Some(server) = MediaServer::of(fillers).filter(MediaServer::gates) else {
        return unproven(held, NO_ADMINISTRATOR);
    };
    let Some(client) = server.administering(ctx).await else {
        return unproven(held, NO_ADMINISTRATOR);
    };
    if ctx.dry_run {
        return would_rotate(held, ROTATING);
    }
    let Some(gate) = asked(ctx, fillers, &server).await else {
        return unproven(held, UNASKED);
    };
    let admitted = gate.admitted().await.unwrap_or_default();
    let turn = match turn(ctx).await {
        Ok(turn) => turn,
        Err(why) => return unproven(held, &why),
    };
    let filed = client.filed_as(GATE_APP).await.unwrap_or_default();
    if let Err(why) = remembered(ctx, &server, GATE_APP, &filed) {
        return unproven(held, &why);
    }
    let Some(old) = crate::seed::run::gate::held(&admitted, &filed) else {
        return unproven(held, UNREPLACEABLE);
    };
    let before = match restated(ctx, fillers, &admitted, &old) {
        Ok(before) => before,
        Err(why) => return unproven(held, &why),
    };
    let minted = match client.mint(GATE_APP).await {
        Ok(minted) => minted,
        Err(failure) => return unproven(held, &said(&failure)),
    };
    let new = New {
        app: GATE_APP,
        server: &server,
        key: &minted,
    };
    let notes = match Box::pin(kept_out(ctx, fillers, &new, &turn)).await {
        Ok(notes) => notes,
        Err(why) => {
            let said = withdrawn(client.as_ref(), &minted, &why).await;
            return unproven(held, &said);
        }
    };
    let after = presenting(&before, &minted);
    let handed = minted.split_whitespace().count() == 1 && gate.admit(&after).await.is_ok();
    if !handed {
        let why = put_back(&gate, client.as_ref(), &before, &old, (&minted, UNWRITTEN)).await;
        return unproven(held, &why);
    }
    if !holds(gate.as_ref(), &minted).await {
        let why = put_back(&gate, client.as_ref(), &before, &old, (&minted, UNHELD)).await;
        return unproven(held, &why);
    }
    if client.answers_to(&minted).await.is_err() {
        let why = put_back(&gate, client.as_ref(), &before, &old, (&minted, UNTAKEN)).await;
        return unproven(held, &why);
    }
    let landed = landed(LANDED, &notes);
    finished(client.as_ref(), &filed, (held, &landed), CONSUMER).await
}

/// The gate, where it can be asked over its contract and may be handed a key `server`
/// holds.
async fn asked(ctx: &Ctx, fillers: &Fillers, server: &MediaServer) -> Option<Arc<dyn Gating>> {
    gating::may_hold(fillers, server.filler.holder()).then_some(())?;
    gating::asked(ctx, fillers).await
}

/// Every route of `admitted` as it is applied, each presenting the credential the core
/// holds for it: `key` on the media server's, and the gate's key on its adapter on each
/// curator's.
///
/// # Errors
///
/// The route whose credential the core holds no copy of.
pub(super) fn restated(
    ctx: &Ctx,
    fillers: &Fillers,
    admitted: &[Admitted],
    key: &str,
) -> Result<Vec<Gated>, String> {
    let curators = crate::seed::run::gate::curator_routes(ctx, fillers, admitted);
    admitted
        .iter()
        .map(|route| {
            let credential = match route.target {
                Target::MediaServer { .. } | Target::Emby { .. } | Target::Plex { .. } => Some(key),
                Target::Curator { .. } => curators
                    .iter()
                    .find(|curator| {
                        curator.path == route.path
                            && sha256(&curator.credential) == route.credential
                    })
                    .map(|curator| curator.credential.as_str()),
            }
            .ok_or_else(|| {
                format!(
                    "lemonfiber holds no copy of the credential the request gate presents on its \
                     route {}, so nothing was minted",
                    route.path
                )
            })?;
            Ok(Gated {
                target: route.target.clone(),
                path: route.path.clone(),
                address: route.address.clone(),
                majors: route.majors.clone(),
                credential: credential.to_owned(),
                tokens: route.tokens.clone(),
            })
        })
        .collect()
}

/// `routes`, the media server's presenting `key`.
fn presenting(routes: &[Gated], key: &str) -> Vec<Gated> {
    routes
        .iter()
        .map(|route| match route.target {
            Target::MediaServer { .. } | Target::Emby { .. } | Target::Plex { .. } => Gated {
                credential: key.to_owned(),
                ..route.clone()
            },
            Target::Curator { .. } => route.clone(),
        })
        .collect()
}

/// Whether the gate answers presenting `key` on its media server route.
async fn holds(gate: &dyn Gating, key: &str) -> bool {
    let hash = sha256(key);
    gate.admitted().await.is_ok_and(|admitted| {
        admitted
            .iter()
            .any(|route| gating::media_pins(&route.target).is_some() && route.credential == hash)
    })
}

/// Hand the gate `before` again and revoke `minted` once the gate answers presenting `old`:
/// `why` the new key did not stay, or that neither was revoked.
async fn put_back(
    gate: &Arc<dyn Gating>,
    client: &dyn AppKeys,
    before: &[Gated],
    old: &str,
    (minted, why): (&str, &str),
) -> String {
    let _ = gate.admit(before).await;
    if !holds(gate.as_ref(), old).await {
        return EITHER.to_owned();
    }
    let said = withdrawn(client, minted, why).await;
    format!("{said}. The old one was handed back")
}

#[cfg(test)]
mod tests;
