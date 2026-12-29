//! The password of the account lemonfiber administers the media server with, after a restore that
//! brought back that server or its adapter alone: the one in force is put back on the server, and
//! the one before it, which the older data takes, opens nothing afterwards.
//!
//! All of it happens where only this machine reaches the server.
//!
//! | The server takes | What is done |
//! |------------------|--------------|
//! | the password in force | its adapter is handed that one |
//! | the one before | that one opens it once, to set the one in force on it |
//! | none, being from before it was given one | it is given the one in force |
//! | another | nothing is changed, and the server stays stopped |

use std::sync::Arc;
use std::time::Duration;

use lemonfiber_contract::capabilities::identity::source;
use lemonfiber_manifest::Manifest;

use crate::app::credentials::reinstating::{reinstated, Reinstated};
use crate::app::targets::{hosted, recorded_secret, MediaServer};
use crate::app::Ctx;
use crate::config::MEDIA_SERVER_ADMIN_USER;

/// How often a server that has not answered yet is asked again.
const POLL: Duration = Duration::from_millis(500);

/// How long a server that closes its administrator's account over wrong passwords is waited for
/// before it is asked again, since it may say no to the right one until then.
const CLOSED: Duration = Duration::from_secs(65);

/// What is said of a server that says nothing of the passwords it takes.
const SILENT: &str = "the service that holds the accounts did not answer";

/// Put the password in force back on the media server of `manifest`, where the data a restore
/// brought back takes another, and hand it to the server's adapter. Answers what is to be said
/// where a sign-in from before was not seen to have ended.
///
/// # Errors
///
/// Why that could not be done, in the operator's words.
pub(super) async fn righted(ctx: &Ctx, manifest: &Manifest) -> Result<Option<String>, String> {
    let Some(server) = hosted(ctx, manifest) else {
        return Ok(None);
    };
    let Some(current) = recorded_secret(ctx, &server.setting).filter(|held| !held.is_empty())
    else {
        return Ok(None);
    };
    let (client, mut found) = answering(ctx, &server).await?;
    let mut is_asked_again = false;
    loop {
        match found {
            Reinstated::Set { still_open } => return Ok(still_open),
            Reinstated::Unsaid => return Err(SILENT.to_owned()),
            Reinstated::Neither => {}
        }
        let claimed = client.claim(MEDIA_SERVER_ADMIN_USER, &current, crate::PRODUCT);
        if claimed.await.unwrap_or(false) {
            server.hand_upstream(ctx, &current)?;
            return Ok(None);
        }
        if is_asked_again {
            return Err(neither(server.name()));
        }
        tokio::time::sleep(CLOSED).await;
        is_asked_again = true;
        found = reinstated(ctx, &server, client.as_ref()).await?;
    }
}

/// `server` over its contract, once it says which password it takes, and what putting the one in
/// force back on it came to.
///
/// # Errors
///
/// That it did not answer within the time a start waits, or what stopped it after it had.
async fn answering(
    ctx: &Ctx,
    server: &MediaServer,
) -> Result<(Arc<dyn source::Fills>, Reinstated), String> {
    let mut waited = Duration::ZERO;
    loop {
        if let Some(client) = Box::pin(server.identifying(ctx)).await {
            let found = reinstated(ctx, server, client.as_ref()).await?;
            if found != Reinstated::Unsaid {
                return Ok((client, found));
            }
        }
        if waited >= ctx.patience {
            return Err(SILENT.to_owned());
        }
        tokio::time::sleep(POLL).await;
        waited += POLL;
    }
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
