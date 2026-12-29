//! The password of the account lemonfiber administers the media server with, after a restore that
//! brought back that server or its adapter alone: the one in force is put back on the server, and
//! the one before it, which the older data takes, opens nothing afterwards.
//!
//! All of it happens where only this machine reaches the server.
//!
//! | The server takes | What is done |
//! |------------------|--------------|
//! | the password in force | its adapter is handed that one |
//! | none, being from before it was given one | it is given the one in force |
//! | the one before | that one opens it once, to set the one in force on it |
//! | neither | nothing is changed, and the server stays stopped |

use std::sync::Arc;
use std::time::Duration;

use lemonfiber_contract::capabilities::identity::source;
use lemonfiber_manifest::Manifest;

use crate::app::targets::{hosted, recorded_secret, replaced_secret, MediaServer};
use crate::app::Ctx;
use crate::config::MEDIA_SERVER_ADMIN_USER;

/// How often a server that has not answered yet is asked again.
const POLL: Duration = Duration::from_millis(500);

/// How long a server that closes its administrator's account over wrong passwords is waited for
/// before it is asked again, since it may say no to the right one until then.
const CLOSED: Duration = Duration::from_secs(65);

/// Put the password in force back on the media server of `manifest`, where the data a restore
/// brought back takes another, and hand it to the server's adapter.
///
/// # Errors
///
/// Why that could not be done, in the operator's words.
pub(super) async fn righted(ctx: &Ctx, manifest: &Manifest) -> Result<(), String> {
    let Some(server) = hosted(ctx, manifest) else {
        return Ok(());
    };
    let Some(current) = recorded_secret(ctx, &server.setting).filter(|held| !held.is_empty())
    else {
        return Ok(());
    };
    let (client, is_taken) = answering(ctx, &server, &current).await?;
    let client = client.as_ref();
    if is_taken {
        return server.hand_upstream(ctx, &current);
    }
    if put_back(ctx, &server, client, &current).await? {
        return Ok(());
    }
    tokio::time::sleep(CLOSED).await;
    if takes(client, &current).await? {
        return server.hand_upstream(ctx, &current);
    }
    if put_back(ctx, &server, client, &current).await? {
        return Ok(());
    }
    Err(neither(server.name()))
}

/// Set `current`, the password in force, on `server`, which refuses it: whether it could be, being
/// opened by the one before it or by none.
///
/// # Errors
///
/// Why it could not, where the server took the one before it.
async fn put_back(
    ctx: &Ctx,
    server: &MediaServer,
    client: &dyn source::Fills,
    current: &str,
) -> Result<bool, String> {
    let before = replaced_secret(ctx, &server.setting);
    let is_before = match &before {
        Some(before) => takes(client, before).await?,
        None => false,
    };
    let Some(before) = before.filter(|_| is_before) else {
        let claimed = client.claim(MEDIA_SERVER_ADMIN_USER, current, crate::PRODUCT);
        if !claimed.await.unwrap_or(false) {
            return Ok(false);
        }
        server.hand_upstream(ctx, current)?;
        return Ok(true);
    };
    server.hand_upstream(ctx, &before)?;
    let set = client.replace_admin_password(current).await;
    server.hand_upstream(ctx, current)?;
    set.map_err(|why| {
        format!(
            "{} came back with an older password for lemonfiber's own account and would not take \
             the one in force: {why}",
            server.name()
        )
    })?;
    if takes(client, &before).await? {
        return Err(format!(
            "{} still takes the older password it came back with, which must not count any more",
            server.name()
        ));
    }
    Ok(true)
}

/// Whether `client` signs its administrator in with `password`.
///
/// # Errors
///
/// That it did not say.
async fn takes(client: &dyn source::Fills, password: &str) -> Result<bool, String> {
    let signed = client.whoever(MEDIA_SERVER_ADMIN_USER, password, crate::PRODUCT);
    let signed = signed.await.map_err(|why| {
        format!("the media server did not say whether it takes a password: {why}")
    })?;
    Ok(signed.is_some())
}

/// `server` over its contract, once it says whether it takes the password `current`, and whether
/// it does.
///
/// # Errors
///
/// That it did not answer within the time a start waits.
async fn answering(
    ctx: &Ctx,
    server: &MediaServer,
    current: &str,
) -> Result<(Arc<dyn source::Fills>, bool), String> {
    let mut waited = Duration::ZERO;
    loop {
        if let Some(client) = Box::pin(server.identifying(ctx)).await {
            if let Ok(is_taken) = takes(client.as_ref(), current).await {
                return Ok((client, is_taken));
            }
        }
        if waited >= ctx.patience {
            return Err("the service that holds the accounts did not answer".to_owned());
        }
        tokio::time::sleep(POLL).await;
        waited += POLL;
    }
}

/// What is said of the media server `name`, which takes no password known here.
fn neither(name: &str) -> String {
    format!(
        "{name} came back with a password for lemonfiber's own account that this computer no \
         longer knows, because it was replaced more than once since the backup. A backup of the \
         whole stack from that time holds that password, and so does restoring a later backup of \
         {name}"
    )
}

#[cfg(test)]
mod tests;
