//! A minted replacement, kept beside the credential it replaces until the service has
//! taken it.
//!
//! The record is the only copy lemonfiber has of a password it minted, so a service
//! given one that was never written down is a service lemonfiber is locked out of. And
//! the credential in force is not overwritten until its replacement is proven, so a
//! rotation that fails anywhere leaves the old one where it was. Both hold because the
//! replacement is written under a name of its own first, set on the service, proven,
//! and only then moved into place.
//!
//! A run that stops between the set and the move leaves the two side by side, and
//! which one the service takes is then a question for the service: [`settled`] asks it
//! at the start of the next command, before anything signs in with either.

use super::reinstating::{reinstated, Reinstated};
use crate::app::targets::{
    forget_secret, hosted, record_secret, recorded_secret, refused_in_a_lock, refused_now,
    refused_since, MediaServer,
};
use crate::app::Ctx;
use crate::config;

/// The name a replacement for `setting` is kept under until the service has taken it.
pub(crate) fn pending(setting: &str) -> String {
    format!("{setting}{}", config::PENDING_SUFFIX)
}

/// Move a replacement the service has taken into place, and take its pending copy away,
/// both journalled under `operation`.
///
/// # Errors
///
/// What the operator is owed where the move would not write: the replacement is in
/// force and is still kept under its pending name, which the next command settles.
pub(crate) fn promoted(
    ctx: &Ctx,
    setting: &str,
    replacement: &str,
    operation: &str,
) -> Result<(), String> {
    record_secret(ctx, setting, replacement, operation).map_err(|failure| {
        config::store::withheld_text(&format!(
            "the service took the replacement, but it could not be moved into place in the \
             record: {failure}. It is kept under {}, and the next command signs in with it \
             and moves it.",
            pending(setting)
        ))
    })?;
    let _ = forget_secret(ctx, &pending(setting), operation);
    Ok(())
}

/// Write a replacement's pending copy again, from the value the rotation still holds,
/// once the service has left it unknown whether the replacement was taken.
///
/// Another command may have settled the pending copy while the service was being asked,
/// having found the credential in force still taken a moment before the service was
/// given its replacement. The copy written here is what the next command asks about, so
/// a replacement the service did take is never left without a record. Best effort: a
/// file that would not take it a moment ago will not take it now either, and what is
/// owed the operator is already said by the failure that brought the rotation here.
pub(super) fn kept(ctx: &Ctx, setting: &str, replacement: &str) {
    let _ = record_secret(ctx, &pending(setting), replacement, super::OPERATION);
}

/// Take a replacement's pending copy away, where the store holds one.
///
/// Best effort: a copy left behind is only ever read where the credential beside it
/// is refused, and [`settled`] takes it away the next time it is asked.
pub(super) fn forgotten(ctx: &Ctx, setting: &str) {
    let _ = forget_secret(ctx, &pending(setting), super::OPERATION);
}

/// Settle every replacement a run left pending: whichever of the two the service takes
/// stays, under the credential's own name, and the pending copy goes. Where it takes both,
/// the replacement stays, since the one before it is on its way out.
///
/// Nothing is asked of any service where nothing is pending, which is every run but the
/// one after a rotation or a first run that stopped part-way. Where the service will not
/// answer, both are left for a later run to ask again. Where it takes neither, both are
/// kept and asked about once more after [`LOCKED`], since a server that has locked the
/// account refuses the right password too, and then only once either is recorded anew, since
/// a service that counts wrong passwords locks its administrator out over a question asked
/// at every command. A run that only says what it would do writes nothing, so it settles nothing
/// either.
pub(crate) async fn settled(ctx: &Ctx) {
    if ctx.dry_run {
        return;
    }
    // Only what is asked about is carried across the questions below: the settings file
    // and the stack are read to find it and let go.
    let asked = {
        if !is_any_pending(ctx) {
            return;
        }
        // A stack that cannot be read has no service to ask, which leaves both for later.
        let Ok(manifest) = ctx.stack.manifest() else {
            return;
        };
        hosted(ctx, &manifest)
    };
    if let Some(server) = asked {
        settle(ctx, &server).await;
    }
}

/// Whether a replacement is left pending in the secret store.
fn is_any_pending(ctx: &Ctx) -> bool {
    crate::settings::Stores::of(ctx)
        .secrets
        .names()
        .any(|name| name.ends_with(config::PENDING_SUFFIX))
}

/// Whether the service took neither the credential recorded for `setting` nor the one
/// waiting to replace it, and neither was recorded since.
pub(crate) fn is_refused(ctx: &Ctx, setting: &str) -> bool {
    refused_since(ctx, &pending(setting), setting)
}

/// Settle the administrator's password of whatever media server fills the identity
/// source, kept under that server's own setting: the replacement moves into place, and to
/// the server's adapter, where the server takes it, whether or not it takes the one in force
/// too, and the one in force stays where the server takes that alone.
pub(crate) async fn settle(ctx: &Ctx, server: &MediaServer) {
    if ctx.dry_run {
        return;
    }
    let replacing = pending(&server.setting);
    let Some(replacement) = recorded_secret(ctx, &replacing) else {
        return;
    };
    if is_refused(ctx, &server.setting) && !refused_in_a_lock(ctx, &replacing, LOCKED) {
        return;
    }
    match taken(ctx, server, &replacement).await {
        Some(true) => {
            let _ = promoted(ctx, &server.setting, &replacement, super::OPERATION)
                .and_then(|()| server.hand_upstream(ctx, &replacement));
            return;
        }
        Some(false) => {}
        None => return,
    }
    let current = recorded_secret(ctx, &server.setting);
    let is_taken = match &current {
        Some(current) => taken(ctx, server, current).await,
        None => Some(false),
    };
    match is_taken {
        Some(true) => forgotten(ctx, &server.setting),
        Some(false) => refused_now(ctx, &replacing),
        None => {}
    }
}

/// How long a server that locked its administrator out over wrong passwords is waited for
/// before it is asked once more.
const LOCKED: std::time::Duration = std::time::Duration::from_secs(130);

/// Set the administrator's password in force on `server` again, where `server` takes the
/// one before it, which opens nothing there afterwards.
///
/// It is asked once, and once more after [`LOCKED`] where it did not say, since a server
/// that locked the account over wrong passwords says nothing of the right one until then.
///
/// # Errors
///
/// What it came to instead: nothing changed where the server takes neither or does not
/// say, which part stopped where it takes one of them, and what is still signed in where
/// the server was not seen to end it.
pub(crate) async fn returned(ctx: &Ctx, server: &MediaServer) -> Result<(), String> {
    let name = server.name();
    let mut came = tried(ctx, server).await?;
    if came == Reinstated::Unsaid {
        ctx.narrator
            .say(&format!(
                "{name} did not say which password it takes. It may have locked the account \
                 for a while over wrong ones, so lemonfiber asks once more in {} seconds.",
                LOCKED.as_secs()
            ))
            .await;
        tokio::time::sleep(LOCKED).await;
        came = tried(ctx, server).await?;
    }
    match came {
        Reinstated::Set { still_open: None } => Ok(()),
        Reinstated::Set {
            still_open: Some(open),
        } => Err(format!(
            "{name} takes the password lemonfiber holds again and refuses the one before it. \
             {open}"
        )),
        Reinstated::Neither => Err(format!(
            "{name} takes neither the password lemonfiber holds nor the one before it, so \
             nothing was changed"
        )),
        Reinstated::Unsaid => Err(format!(
            "{name} did not say which password it takes, so nothing was changed"
        )),
    }
}

/// What setting the password in force on `server` came to, asked once.
async fn tried(ctx: &Ctx, server: &MediaServer) -> Result<Reinstated, String> {
    match Box::pin(server.identifying(ctx)).await {
        Some(client) => reinstated(ctx, server, client.as_ref()).await,
        None => Ok(Reinstated::Unsaid),
    }
}

/// Whether the server signs its administrator in with `password`: yes, no, or nothing
/// where it would not say.
async fn taken(ctx: &Ctx, server: &MediaServer, password: &str) -> Option<bool> {
    let source = Box::pin(server.identifying(ctx)).await?;
    source
        .whoever(config::MEDIA_SERVER_ADMIN_USER, password, crate::PRODUCT)
        .await
        .ok()
        .map(|signed| signed.is_some())
}

#[cfg(test)]
mod tests;
