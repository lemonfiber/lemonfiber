//! The keys the core makes at the media server for the services it builds, kept out by the
//! stream guard in front of it: each named to the guard by its SHA-256 alone, and never
//! handed to it.
//!
//! A guard is told of them from minor `1` of `stream.guard`. One at minor `0` is handed
//! neither a key's SHA-256, nor a token field, nor where a member is told apart, and
//! refuses none of the keys, which the doctor says.

use lemonfiber_contract::capabilities::stream::guard;

use super::targets::{spoken, MediaServer, Spoken};
use super::Ctx;
use crate::app_keys::MINTED_FOR;
use crate::ports::digest::sha256;
use crate::ports::service::{Failure, Guarded, Guarding};
use crate::wiring::{Filler, Fillers};

/// The minor of `stream.guard` a guard keeps keys out from.
const MINOR: u32 = 1;

/// Why a key is handed to nobody while the guard cannot be told of it.
const UNTOLD: &str = "the stream guard could not be told to refuse the new key";

/// What the guard is told `key` by, as a service sends it: without what stands around it.
fn named(key: &str) -> String {
    sha256(key.trim())
}

/// Whether `guarding` speaks the minor a guard keeps keys out from.
pub(crate) fn keeps(guarding: &Filler) -> bool {
    guarding
        .declares(guard::CAPABILITY, guard::MAJOR)
        .is_some_and(|minor| minor >= MINOR)
}

/// Why no stream guard is told anything while several could be and none is chosen: nothing
/// where one is, where none is here, and where one of them is the operator's own to run.
pub(crate) fn undecided(fillers: &Fillers) -> Option<String> {
    if fillers.filling(guard::CAPABILITY).is_some() {
        return None;
    }
    let guards = |one: &&Filler| one.provides.iter().any(|name| name == guard::CAPABILITY);
    let named: Vec<&str> = fillers
        .services()
        .filter(guards)
        .map(|one| one.id.as_str())
        .collect();
    let theirs = fillers.unmanaged().any(|one| guards(&one));
    (named.len() > 1 && !theirs).then(|| {
        format!(
            "{} each guard the media server's streams and none is chosen; choose one with \
             `lemonfiber wiring fill`",
            named.join(" and ")
        )
    })
}

/// Have the stream guard keep `key` out, before anything is handed it. Nothing is told
/// where no guard is here, the guard speaks minor `0`, or it holds no envelope yet and so
/// lets nobody in. With several and none chosen no key may be handed out: each still
/// enforces what it was last handed, and would let the new one through.
///
/// # Errors
///
/// Why the guard could not be told, where it is one to tell.
pub(crate) async fn kept_out(ctx: &Ctx, fillers: &Fillers, key: &str) -> Result<(), String> {
    let Some((guarding, _)) = fillers.filling(guard::CAPABILITY) else {
        return undecided(fillers).map_or(Ok(()), |why| Err(format!("{UNTOLD}: {why}")));
    };
    if !keeps(guarding) {
        return Ok(());
    }
    match Box::pin(spoken(ctx, guarding, guard::CAPABILITY, guard::MAJOR)).await {
        Spoken::Over(adapter) => told(&guard::Adapter(adapter), named(key)).await,
        Spoken::Unanswered | Spoken::Not => {
            Err(format!("{UNTOLD}: it does not answer over its contract"))
        }
    }
}

/// Have `guard` keep the key with SHA-256 `key` out beside those it keeps out.
async fn told(guard: &dyn Guarding, key: String) -> Result<(), String> {
    let untold = |failure: &Failure| format!("{UNTOLD}: {failure}");
    let Some(mut held) = guard.guarding().await.map_err(|why| untold(&why))? else {
        return Ok(());
    };
    if held.kept_out.contains(&key) {
        return Ok(());
    }
    held.kept_out.push(key);
    held.kept_out.sort_unstable();
    guard.guard(&held).await.map_err(|why| untold(&why))
}

/// `envelope` as `guarding` is handed it, `guard` being it over its contract: naming every
/// key filed at the media server under a name of the core's own, or where those cannot be
/// read the ones it names now; and where it speaks minor `0`, no key, no token field and no
/// path a member is told apart at.
pub(crate) async fn fitted(
    ctx: &Ctx,
    fillers: &Fillers,
    guarding: &Filler,
    guard: &dyn Guarding,
    mut envelope: Guarded,
) -> Guarded {
    if !keeps(guarding) {
        envelope.kept_out.clear();
        envelope.declared.token.fields.clear();
        envelope.declared.token.known_at = None;
        return envelope;
    }
    envelope.kept_out = match filed(ctx, fillers).await {
        Some(keys) => {
            let mut keys: Vec<String> = keys.into_iter().map(|(_, key)| key).collect();
            keys.sort_unstable();
            keys.dedup();
            keys
        }
        None => guard
            .guarding()
            .await
            .ok()
            .flatten()
            .map(|held| held.kept_out)
            .unwrap_or_default(),
    };
    envelope
}

/// Every key filed at the media server under a name of the core's own, as that name and
/// the key's SHA-256; nothing where they cannot be read.
pub(crate) async fn filed(ctx: &Ctx, fillers: &Fillers) -> Option<Vec<(&'static str, String)>> {
    let client = MediaServer::of(fillers)?.administering(ctx).await?;
    let mut keys = Vec::new();
    for app in MINTED_FOR {
        let held = client.filed_as(app).await.ok()?;
        keys.extend(held.iter().map(|key| (*app, named(key))));
    }
    Some(keys)
}

/// Why `held`, what a guard enforces once it was handed `wanted`, is not what it was
/// handed: nothing where it refuses every key it was told of.
pub(crate) fn unrefused(wanted: &Guarded, held: Option<&Guarded>) -> Option<String> {
    let refused = held.map_or(&[][..], |held| held.kept_out.as_slice());
    let missing = wanted
        .kept_out
        .iter()
        .filter(|key| !refused.contains(key))
        .count();
    (missing > 0).then(|| {
        format!(
            "the stream guard enforces what it was handed and does not refuse {missing} of \
             lemonfiber's own keys"
        )
    })
}

#[cfg(test)]
mod tests;
