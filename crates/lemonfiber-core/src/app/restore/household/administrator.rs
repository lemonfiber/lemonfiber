//! The password of the account lemonfiber administers the media server with, after a restore that
//! brought back that server or its adapter alone: the one in force is put back on the server, and
//! the one before it, which the older data takes, opens nothing afterwards.
//!
//! All of it happens where only this machine reaches the server.
//!
//! | The server | What is done |
//! |------------|--------------|
//! | takes the password in force | its adapter is handed that one |
//! | takes the one before | that one opens it once, to set the one in force on it |
//! | opens without one | it is given the one in force, one being made and kept where none is |
//! | takes another | nothing is changed, and the server stays stopped |
//! | was never set up | its first setup is finished with the one in force |

use std::sync::Arc;
use std::time::Duration;

use lemonfiber_contract::capabilities::identity::source;
use lemonfiber_manifest::Manifest;
use tokio::time::Instant;

use crate::app::credentials::reinstating::{reinstated, Reinstated};
use crate::app::staying::{given_where_none, held_or_made, withheld, Unsecured};
use crate::app::targets::{hosted, MediaServer};
use crate::app::Ctx;
use crate::config::MEDIA_SERVER_ADMIN_USER;

/// How often a server that has not answered yet is asked again.
const POLL: Duration = Duration::from_millis(500);

/// How long a server that closes its administrator's account over wrong passwords is waited for
/// before it is asked again, since it may say no to the right one until then.
const CLOSED: Duration = Duration::from_secs(65);

/// What is said of a server that says nothing of the passwords it takes.
const SILENT: &str = "the service that holds the accounts did not answer";

/// Why the password in force is not on the media server a restore brought back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Unrighted {
    /// The server stays stopped, for this.
    Shut(String),
    /// Its administrator's account opens without a password and could not be given one, for
    /// `why`: somebody at this machine gives it the one kept as `held_as`.
    Open {
        /// Why it could not be given.
        why: String,
        /// The setting the password to give it is kept under.
        held_as: String,
    },
}

/// What the media server a restore brought back is found to be.
enum Found {
    /// Its first setup was never finished, and is now.
    SetUp,
    /// It is set up, and putting the password in force on it over the one before came to this.
    Told(Arc<dyn source::Fills>, Reinstated),
}

/// Put the password in force back on the media server of `manifest`, where the data a restore
/// brought back takes another or none, and hand it to the server's adapter. Answers what is to
/// be said where a sign-in from before was not seen to have ended.
///
/// # Errors
///
/// Why that could not be done.
pub(super) async fn righted(ctx: &Ctx, manifest: &Manifest) -> Result<Option<String>, Unrighted> {
    let Some(server) = hosted(ctx, manifest).filter(|server| !server.claimed()) else {
        return Ok(None);
    };
    let mut is_asked_again = false;
    loop {
        let client = match answering(ctx, &server).await.map_err(Unrighted::Shut)? {
            Found::SetUp => return Ok(None),
            Found::Told(_, Reinstated::Set { still_open }) => return Ok(still_open),
            Found::Told(client, _) => client,
        };
        match given_where_none(ctx, &server, client.as_ref()).await {
            Ok(()) => return Ok(None),
            Err(Unsecured::Open(why)) => {
                let held_as = server.setting.clone();
                return Err(Unrighted::Open { why, held_as });
            }
            Err(unsaid @ Unsecured::Unsaid) => return Err(Unrighted::Shut(unsaid.why())),
            Err(Unsecured::Neither(_)) if is_asked_again => {
                return Err(Unrighted::Shut(neither(server.name())));
            }
            Err(Unsecured::Neither(_)) => tokio::time::sleep(CLOSED).await,
        }
        is_asked_again = true;
    }
}

/// `server` over its contract, once it says which password it takes, or once its first setup, which
/// data from before it was finished leaves to whoever reaches the server first, is finished.
///
/// A server that still starts may say that its first setup is not finished where it is, so one that
/// does not take it is asked again.
///
/// # Errors
///
/// That it did not answer within the time a start waits, why its setup could not be finished in
/// that time, or what stopped it after it had answered, in the operator's words.
async fn answering(ctx: &Ctx, server: &MediaServer) -> Result<Found, String> {
    let asked = Instant::now();
    let mut why = SILENT.to_owned();
    loop {
        if let Some(client) = Box::pin(server.identifying(ctx)).await {
            if matches!(client.startup_completed().await, Ok(false)) {
                let password = held_or_made(ctx, server)?;
                let made = client.create_admin(MEDIA_SERVER_ADMIN_USER, &password);
                match made.await {
                    Ok(()) => {
                        server.hand_upstream(ctx, &password)?;
                        return Ok(Found::SetUp);
                    }
                    Err(failure) => {
                        why = unfinished(server.name(), &withheld(&failure, &password));
                    }
                }
            } else {
                let found = reinstated(ctx, server, client.as_ref()).await?;
                if found != Reinstated::Unsaid {
                    return Ok(Found::Told(client, found));
                }
            }
        }
        if asked.elapsed() >= ctx.patience {
            return Err(why);
        }
        tokio::time::sleep(POLL).await;
    }
}

/// What is said of the media server `name`, whose first setup could not be finished for `why`.
fn unfinished(name: &str, why: &str) -> String {
    format!(
        "{name} came back from before its first setup was finished, and that could not be finished \
         now: {why}"
    )
}

/// What is said of the media server `name`, which takes no password known here.
fn neither(name: &str) -> String {
    format!(
        "{name} came back with a password for lemonfiber's own account that this computer does not \
         hold any more. Restore a later backup of {name}, or a backup of the whole stack from that \
         time, which holds that password"
    )
}

#[cfg(test)]
mod tests;
