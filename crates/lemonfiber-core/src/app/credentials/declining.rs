//! The decline service's media server key, as the inventory lists it, prints it and
//! replaces it.
//!
//! It is held by the decline service, and asked of it only over `invite.decline`: the
//! service answers the key's SHA-256 alone, and the key itself is the core's own copy, the
//! one filed under the service's name in the media server that hashes to it.
//!
//! **A replacement keeps a working key at every moment.** A new key is minted, named to the
//! stream guard as one it refuses, handed to the service, proven by the SHA-256 it answers
//! and against the media server, and only then is the old one revoked. Where any step fails
//! the new key is revoked and the old one handed back. A revocation of the old key that the
//! media server refuses leaves it filed under the service's name and held by nothing, which
//! the next seed revokes.

use std::sync::Arc;

use lemonfiber_manifest::Service;
use lemonfiber_sidecar::TokenHash;

use super::rotating::{finished, landed, said, unproven, would_rotate};
use crate::app::invite::declining;
use crate::app::keeping_out::{kept_out, remembered, turn::turn, New};
use crate::app::Ctx;
use crate::app_keys::{withdrawn, DECLINE_APP};
use crate::credential::{Held, Origin, Rotation, State};
use crate::ports::service::{AppKeys, Declining, KeyHeld};
use crate::wiring::Fillers;

/// What the key is recorded as.
pub(crate) const SETTING: &str = "decline/jellyfin.key";

/// What the inventory calls it.
const NAME: &str = "Media server decline key";

/// Where it lives.
const LOCATION: &str = "held by the decline service";

/// The one thing that authenticates with it.
const CONSUMER: &str = "the decline service, which switches off an invitation the invitee refuses";

/// What is said where the key is not there.
const ABSENT: &str = "Media server decline key is not there yet, so the decline service cannot \
                      switch off an invitation anybody refuses. Run lemonfiber seed.";

/// What a rehearsal says a replacement would take.
const ROTATING: &str = "a real run would mint a new key on the media server, hand it to the \
                        decline service, prove the service holds it and the media server takes \
                        it, and only then revoke the old one. Nothing was minted here, and \
                        nothing was handed over.";

/// What a landed replacement says.
const LANDED: &str = "The media server took the new key, and the decline service holds it";

/// What is said where the service cannot be asked, or may not be handed the key.
const UNASKED: &str = "the decline service cannot be asked over its contract, or is not one the \
                       media server's key may be handed to, so nothing was minted";

/// Why there is no key to replace.
const UNREPLACEABLE: &str = "the decline service did not answer holding a key the media server \
                             lists, so there is nothing to replace and nothing was minted; run \
                             lemonfiber seed";

/// Why there is nothing to mint with.
pub(super) const NO_ADMINISTRATOR: &str =
    "lemonfiber holds no administrator for this media server, so there is nothing to mint \
     a key with; run lemonfiber seed";

/// Why a new key was revoked before it was ever used.
const UNWRITTEN: &str = "the new key could not be handed to the decline service";

/// Why a new key was revoked once the media server refused it.
pub(super) const UNTAKEN: &str = "The media server did not take the new key";

/// Why a new key was revoked once the service did not hold it.
const UNHELD: &str = "the decline service did not answer holding the new key";

/// Why neither key was revoked where the service did not answer holding the old one again.
const EITHER: &str = "the new key could not be proven, and the decline service did not answer \
                      holding the old one again, so neither was taken away on the media server: \
                      whichever of the two it holds is still listed there. Once the service \
                      answers, rotate this key again, which takes away every key it does not hold";

/// The key's line in the inventory, where the stack runs the decline service: there where
/// the service answers holding one.
///
/// Read off the service alone, so listing what the stack holds asks the media server
/// nothing; the key itself is only read where the operator asks to see it.
pub(super) async fn held(ctx: &Ctx, services: &[Service], fillers: &Fillers) -> Option<Held> {
    declining::service(services)?;
    let holding = match declining::asked(ctx, fillers).await {
        Some(decline) => decline.held().await.is_ok_and(|held| held.is_some()),
        None => false,
    };
    Some(Held {
        name: NAME.to_owned(),
        setting: SETTING.to_owned(),
        consumers: vec![CONSUMER.to_owned()],
        location: LOCATION.to_owned(),
        origin: Origin::Lemonfiber,
        from: crate::origin::Origin::Bundled,
        state: if holding {
            State::Active
        } else {
            State::Absent
        },
        fingerprint: None,
        advisory: (!holding).then(|| ABSENT.to_owned()),
    })
}

/// The core's own copy of the key the decline service holds.
pub(super) async fn value(ctx: &Ctx, fillers: &Fillers) -> Option<String> {
    let decline = declining::asked(ctx, fillers).await?;
    let holding = decline.held().await.ok()??;
    let server = crate::app::targets::declined_server(fillers)?;
    let client = server.administering(ctx).await?;
    let filed = client.filed_as(DECLINE_APP).await.ok()?;
    crate::seed::run::decline::named_by(&filed, &holding.key)
}

/// Replace the key, keeping a working one at every moment.
pub(super) async fn rotate(ctx: &Ctx, held: &Held, fillers: &Fillers) -> Rotation {
    let Some(server) = crate::app::targets::declined_server(fillers) else {
        return unproven(held, NO_ADMINISTRATOR);
    };
    let Some(client) = server.administering(ctx).await else {
        return unproven(held, NO_ADMINISTRATOR);
    };
    if ctx.dry_run {
        return would_rotate(held, ROTATING);
    }
    let Some(decline) = asked(ctx, fillers, &server.filler).await else {
        return unproven(held, UNASKED);
    };
    let holding = decline.held().await.ok().flatten();
    let turn = match turn(ctx).await {
        Ok(turn) => turn,
        Err(why) => return unproven(held, &why),
    };
    let filed = client.filed_as(DECLINE_APP).await.unwrap_or_default();
    if let Err(why) = remembered(ctx, &server, DECLINE_APP, &filed) {
        return unproven(held, &why);
    }
    let Some((old, KeyHeld { pins, .. })) = holding.and_then(|holding| {
        crate::seed::run::decline::named_by(&filed, &holding.key).map(|old| (old, holding))
    }) else {
        return unproven(held, UNREPLACEABLE);
    };
    let minted = match client.mint(DECLINE_APP).await {
        Ok(minted) => minted,
        Err(failure) => return unproven(held, &said(&failure)),
    };
    let key = minted.trim();
    if key.is_empty() || key.split_whitespace().nth(1).is_some() {
        let said = withdrawn(client.as_ref(), &minted, UNWRITTEN).await;
        return unproven(held, &said);
    }
    let new = New {
        app: DECLINE_APP,
        server: &server,
        key,
    };
    let notes = match Box::pin(kept_out(ctx, fillers, &new, &turn)).await {
        Ok(notes) => notes,
        Err(why) => {
            let said = withdrawn(client.as_ref(), &minted, &why).await;
            return unproven(held, &said);
        }
    };
    let fingerprint = TokenHash::of(key);
    if decline.hold(&minted, &pins, None).await.is_err() {
        let why = put_back(
            &decline,
            client.as_ref(),
            (&old, &pins),
            (&minted, UNWRITTEN),
        )
        .await;
        return unproven(held, &why);
    }
    if !holds(decline.as_ref(), &fingerprint).await {
        let why = put_back(&decline, client.as_ref(), (&old, &pins), (&minted, UNHELD)).await;
        return unproven(held, &why);
    }
    if client.answers_to(&minted).await.is_err() {
        let why = put_back(&decline, client.as_ref(), (&old, &pins), (&minted, UNTAKEN)).await;
        return unproven(held, &why);
    }
    let landed = landed(LANDED, &notes);
    finished(client.as_ref(), &filed, (held, &landed), CONSUMER).await
}

/// The decline service under `project`, where it can be asked and may be handed a key
/// the media server `server` holds.
async fn asked(
    ctx: &Ctx,
    fillers: &Fillers,
    server: &crate::wiring::Filler,
) -> Option<Arc<dyn Declining>> {
    declining::may_hold(fillers, server).then_some(())?;
    declining::asked(ctx, fillers).await
}

/// Hand the service `old` again, with the certificates it accepted, and revoke `minted` once
/// the service answers holding `old`: `why` the new key did not stay, or that neither was
/// revoked.
async fn put_back(
    decline: &Arc<dyn Declining>,
    client: &dyn AppKeys,
    (old, pins): (&str, &[String]),
    (minted, why): (&str, &str),
) -> String {
    let _ = decline.hold(old, pins, None).await;
    if !holds(decline.as_ref(), &TokenHash::of(old)).await {
        return EITHER.to_owned();
    }
    let said = withdrawn(client, minted, why).await;
    format!("{said}. The old one was handed back")
}

/// Whether the service answers holding the key of `fingerprint`.
async fn holds(decline: &dyn Declining, fingerprint: &TokenHash) -> bool {
    decline
        .held()
        .await
        .is_ok_and(|holding| holding.is_some_and(|holding| holding.key == fingerprint.as_str()))
}

#[cfg(test)]
mod tests;
