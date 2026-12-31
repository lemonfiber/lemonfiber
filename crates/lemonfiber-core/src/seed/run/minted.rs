//! The media server keys lemonfiber mints for the services it builds, each filed under the
//! name of the service that holds it.
//!
//! What every such key has in common is here: minting one that is a single word,
//! revoking what nothing holds, and saying how many are filed under a name. Where each
//! is handed over is the service's own step.

use super::Ctx;
use crate::app::keeping_out::{self, remembered, turn::Turn, New};
use crate::app::targets::MediaServer;
use crate::app_keys::{unrevoked, withdrawn, OPEN};
use crate::ports::service::AppKeys;
use crate::seed::{State, Wiring};

/// Mint a key filed under `app`, refusing one that is not a single word.
///
/// A key that is not one word is revoked again at once, so nothing is left on the
/// server that nothing could hold.
pub(super) async fn mint(client: &dyn AppKeys, app: &str) -> Result<String, State> {
    let key = client
        .mint(app)
        .await
        .map_err(|failure| crate::seed::unreached(&failure))?;
    if key.split_whitespace().count() == 1 {
        return Ok(key);
    }
    let why = "the media server minted a key that is not one word";
    Err(State::Failed {
        detail: withdrawn(client, &key, why).await,
    })
}

/// Remember the key `new` and have the stream guard keep it out in the turn `turn`, saying
/// aloud what is to be said of a guard that is told nothing.
///
/// # Errors
///
/// Why the key may be handed to nobody.
pub(super) async fn kept_out(
    ctx: &Ctx,
    fillers: &crate::wiring::Fillers,
    new: &New<'_>,
    turn: &Turn,
) -> Result<(), String> {
    for said in Box::pin(keeping_out::kept_out(ctx, fillers, new, turn)).await? {
        ctx.narrator.say(&said).await;
    }
    Ok(())
}

/// `state`, which kept `key` from being handed to anybody, once the key is taken back: the
/// failure to take it back, where the server did not.
pub(super) async fn unhanded(client: &dyn AppKeys, key: &str, state: State) -> State {
    match client.revoke(key).await {
        Ok(()) => state,
        Err(failure) => State::Failed {
            detail: format!(
                "a new key nobody holds could not be revoked again: {failure}. It opens the \
                 media server until lemonfiber seed revokes it"
            ),
        },
    }
}

/// What revoking each of `keys` comes to, as a state: wired, or how many were not revoked and
/// open the media server still.
pub(super) async fn revoking<'a>(
    client: &dyn AppKeys,
    keys: impl IntoIterator<Item = &'a String>,
) -> State {
    unrevoked(client, keys)
        .await
        .map_or(State::Wired, |detail| State::Failed { detail })
}

/// Whether `wiring` says of a key that the media server did not revoke it, which a later pass
/// may since have had it do.
pub(super) fn left_open(wiring: &Wiring) -> bool {
    matches!(&wiring.state, State::Failed { detail } if detail.contains(OPEN))
}

/// How many keys are filed under `app`, said as a reader would.
pub(super) fn count(app: &str, keys: usize) -> String {
    match keys {
        0 => format!("no key filed as {app}"),
        1 => format!("one key filed as {app}"),
        many => format!("{many} keys filed as {app}"),
    }
}

/// Nothing holds the keys filed under `app` at `server` any more: remember and revoke
/// every one, reported as `connection`. Nothing where none is filed.
pub(super) async fn retired(
    ctx: &Ctx,
    client: &dyn AppKeys,
    (server, app): (&MediaServer, &str),
    connection: &str,
    filed: &[String],
) -> Option<Wiring> {
    if filed.is_empty() {
        return None;
    }
    let state = if ctx.dry_run {
        State::WouldWire {
            yours: Some(count(app, filed.len())),
            ours: Some(count(app, 0)),
        }
    } else if let Err(detail) = remembered(ctx, server, app, filed) {
        State::Failed { detail }
    } else {
        revoking(client, filed).await
    };
    Some(Wiring::settled(connection.to_owned(), state))
}
