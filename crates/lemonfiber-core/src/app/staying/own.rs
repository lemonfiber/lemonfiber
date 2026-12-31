//! The password of the account lemonfiber signs in to the media server with, where older data
//! brought that account back without one: it is given the one lemonfiber holds for it, while
//! only this machine reaches the server.
//!
//! | The account opens with | What is done |
//! |------------------------|--------------|
//! | the password held | nothing |
//! | no password | it is given the one held, one being made and kept first where none is |
//! | neither | nothing, and that is said |
//!
//! The server's adapter signs in with what lemonfiber wrote down for it, so it is handed an
//! empty password for this alone, and the one held again whatever came of it.

use std::sync::Arc;

use lemonfiber_contract::capabilities::identity::source;
use lemonfiber_manifest::Manifest;

use crate::app::targets::{hosted, identity, MediaServer};
use crate::app::Ctx;
use crate::config::store::{withheld_text, REDACTED};
use crate::config::{MEDIA_SERVER_ADMIN_USER, PROVING_DEVICE};
use crate::ports::service::{Failure, Member};
use crate::secret::{generate, NO_RANDOMNESS_FOR_PASSWORD};

/// The password of an account that has none.
const NONE: &str = "";

/// What is said of a server that says nothing of the passwords it takes.
const SILENT: &str = "the service that holds the accounts did not say which password it takes";

/// What is said of a server that could not be asked over its contract.
pub(crate) const UNANSWERED: &str = "the service that holds the accounts did not answer";

/// What is said where no one service here is settled on as what holds the accounts.
const UNSETTLED: &str = "the service that holds the accounts did not answer: no one service \
                         installed here is settled on as that";

/// What is said of a server that answered `failure` in place of what it was asked.
fn unanswered(failure: &Failure) -> String {
    format!("{UNANSWERED}: {}", withheld_text(&failure.to_string()))
}

/// What is said of `server`, which could not be asked, with why there is no way to it.
pub(crate) async fn unreached(ctx: &Ctx, server: &MediaServer) -> String {
    let why = server.unreached(ctx).await.map(|why| format!(": {why}"));
    format!("{UNANSWERED}{}", why.unwrap_or_default())
}

/// The service that holds the accounts, with who it holds, where it answers now.
///
/// # Errors
///
/// What it answered instead, in the operator's words.
pub(crate) async fn household(
    ctx: &Ctx,
    manifest: &Manifest,
) -> Result<(Arc<dyn source::Fills>, Vec<Member>), String> {
    let Some(server) = identity(ctx, manifest).await else {
        let hosted = hosted(ctx, manifest).ok_or_else(|| UNSETTLED.to_owned())?;
        return Err(unreached(ctx, &hosted).await);
    };
    let all = server.household().await.map_err(|why| unanswered(&why))?;
    Ok((server, all))
}

/// What giving lemonfiber's own account its password came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Secured {
    /// It opened with the one held already.
    Already,
    /// It opened without one, and opens with the one held alone now.
    Given,
}

/// Why lemonfiber's own account does not open with the password held for it alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Unsecured {
    /// The server did not say which password it takes.
    Unsaid,
    /// It opens neither with the one held nor without one.
    Neither(String),
    /// It opened without one, and is not known to open with the one held alone since.
    Open(String),
}

impl Unsecured {
    /// Why, in the operator's words.
    pub(crate) fn why(self) -> String {
        match self {
            Self::Unsaid => SILENT.to_owned(),
            Self::Neither(why) | Self::Open(why) => why,
        }
    }
}

/// Have lemonfiber's own account on the media server of `manifest` open with the password held
/// for it, where it opens without one.
///
/// # Errors
///
/// Why it does not open with that password alone.
pub(crate) async fn own_secured(ctx: &Ctx, manifest: &Manifest) -> Result<Secured, Unsecured> {
    let server = hosted(ctx, manifest).ok_or(Unsecured::Unsaid)?;
    let client = identity(ctx, manifest).await.ok_or(Unsecured::Unsaid)?;
    if let Some(held) = server.recorded_password(ctx) {
        if opens(client.as_ref(), &held).await? {
            return Ok(Secured::Already);
        }
    }
    given_where_none(ctx, &server, client.as_ref()).await?;
    Ok(Secured::Given)
}

/// Whether the service that holds the accounts does not open the account lemonfiber signs in
/// with to the password held for it: not where it did not say, nor where none is held.
pub(crate) async fn own_refused(ctx: &Ctx, manifest: &Manifest) -> bool {
    let held = hosted(ctx, manifest)
        .and_then(|server| server.recorded_password(ctx))
        .filter(|held| !held.is_empty());
    let server = identity(ctx, manifest).await;
    let Some((server, password)) = server.zip(held) else {
        return false;
    };
    let opened = server.whoever(MEDIA_SERVER_ADMIN_USER, &password, PROVING_DEVICE);
    matches!(opened.await, Ok(None))
}

/// Why the older data of `plugin` tells nobody who is in it: [`own_refused`] of it.
pub(crate) fn own_shut_out(plugin: &str) -> String {
    format!(
        "the account {MEDIA_SERVER_ADMIN_USER}, which lemonfiber signs in to {plugin} with, does \
         not open in the older data with the password lemonfiber holds for it: it may have had \
         another then, or none, or have been switched off. So nobody can tell who is in that \
         data, or keep anybody out of it. The password of {MEDIA_SERVER_ADMIN_USER} is set in \
         {plugin} itself, in the data it has now and never in the older data, so undoing this \
         update again ends the same way"
    )
}

/// Give the account the password held for it where it opens without one, which is known not to
/// open with the one held; one is made and kept first where none is.
///
/// # Errors
///
/// Why it does not open with that password alone, with the server's adapter handed it all the
/// same where the account opened without one.
pub(crate) async fn given_where_none(
    ctx: &Ctx,
    server: &MediaServer,
    client: &dyn source::Fills,
) -> Result<(), Unsecured> {
    let name = server.name();
    if !opens(client, NONE).await? {
        return Err(Unsecured::Neither(format!(
            "{MEDIA_SERVER_ADMIN_USER} opens in {name} neither with the password lemonfiber \
             holds for it nor without one"
        )));
    }
    let password = held_or_made(ctx, server).map_err(Unsecured::Open)?;
    let taken = replaced(ctx, server, client, &password).await;
    taken.map_err(Unsecured::Open)?;
    let left = |what: &str| Err(Unsecured::Open(format!("{MEDIA_SERVER_ADMIN_USER} {what}")));
    if opens(client, NONE).await? {
        return left(&format!(
            "still opens in {name} without a password after it was given one"
        ));
    }
    if !opens(client, &password).await? {
        return left(&format!(
            "does not open in {name} with the password it was given"
        ));
    }
    Ok(())
}

/// The password held for `server`'s own account, or one made and kept before the server is given
/// it.
///
/// # Errors
///
/// Why none could be made or kept.
pub(crate) fn held_or_made(ctx: &Ctx, server: &MediaServer) -> Result<String, String> {
    if let Some(held) = server.recorded_password(ctx) {
        return Ok(held);
    }
    let made = generate(ctx.seams.random.as_ref()).ok_or(NO_RANDOMNESS_FOR_PASSWORD)?;
    server.record_password(ctx, &made)?;
    Ok(made)
}

/// Ask `server`, signed in to without a password, to give its own account `password`.
///
/// # Errors
///
/// Why it did not, in the operator's words.
async fn replaced(
    ctx: &Ctx,
    server: &MediaServer,
    client: &dyn source::Fills,
    password: &str,
) -> Result<(), String> {
    server.hand_upstream(ctx, NONE)?;
    let taken = client.replace_admin_password(password).await;
    server.hand_upstream(ctx, password)?;
    taken.map_err(|failure| {
        format!(
            "{} did not give {MEDIA_SERVER_ADMIN_USER}, which came back without a password, the \
             one lemonfiber holds for it: {}",
            server.name(),
            withheld(&failure, password)
        )
    })
}

/// Whether the account opens with `password`.
///
/// # Errors
///
/// That the server did not say.
async fn opens(client: &dyn source::Fills, password: &str) -> Result<bool, Unsecured> {
    let signed = client.whoever(MEDIA_SERVER_ADMIN_USER, password, PROVING_DEVICE);
    let signed = signed.await.map_err(|_| Unsecured::Unsaid)?;
    Ok(signed.is_some())
}

/// `failure` as a report may carry it: `password` taken out, then withheld as every service's
/// words are.
pub(crate) fn withheld(failure: &Failure, password: &str) -> String {
    withheld_text(&failure.to_string().replace(password, REDACTED))
}

#[cfg(test)]
mod tests;
