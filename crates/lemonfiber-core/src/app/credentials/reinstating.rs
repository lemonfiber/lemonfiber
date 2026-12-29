//! Setting the password in force on a media server that takes the one before it.
//!
//! The earlier password opens the server once, for that alone, and is never recorded as
//! the one in force. What follows says it is done only once the server was seen to refuse
//! the earlier password and to take the one in force. It stays in the
//! store as the one before, since the data a backup of the media server alone holds takes it.
//!
//! | Cut off after | What the server takes | What the next asking finds |
//! |---------------|-----------------------|----------------------------|
//! | the earlier password is handed to the adapter | the earlier one | the password in force on record as refused, and the earlier one still kept: it is done again |
//! | the server was given the one in force | the one in force | that one taken: the adapter is handed it, and the rest is done |
//! | the adapter is handed it | the one in force | the same |

use lemonfiber_contract::capabilities::identity::source;

use super::pending::forgotten;
use crate::app::targets::{recorded_secret, refused_now, replaced_secret, taken_now, MediaServer};
use crate::app::Ctx;
use crate::config::store::{withheld_text, REDACTED};
use crate::config::MEDIA_SERVER_ADMIN_USER;
use crate::ports::service::{Failure, Signed};

/// What setting the password in force on a media server again came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Reinstated {
    /// The server takes the password in force and refuses the earlier one, where one is kept,
    /// with what is to be said where a sign-in from before was not seen to have ended.
    Set {
        /// Which sign-ins those are, in the operator's words.
        still_open: Option<String>,
    },
    /// The server takes none that is kept, so nothing was changed.
    Neither,
    /// The server did not say which it takes, so nothing was changed.
    Unsaid,
}

/// The password in force and the one before it where one is kept, neither ever said.
struct Passwords {
    in_force: String,
    earlier: Option<String>,
}

impl Passwords {
    /// `failure` as a report may carry it: both passwords taken out, then withheld as every
    /// service's words are.
    fn withheld(&self, failure: &Failure) -> String {
        let said = std::iter::once(&self.in_force)
            .chain(&self.earlier)
            .filter(|one| !one.is_empty())
            .fold(failure.to_string(), |said, one| said.replace(one, REDACTED));
        withheld_text(&said)
    }
}

/// Set the password in force on `server`, asked through `client`, where it takes the one
/// before it instead.
///
/// Where the server takes the password in force already, its adapter is handed it and the
/// rest is proven the same, which is what finishes a run that was cut off.
///
/// # Errors
///
/// What stopped it, in the operator's words, where the server took either.
pub(crate) async fn reinstated(
    ctx: &Ctx,
    server: &MediaServer,
    client: &dyn source::Fills,
) -> Result<Reinstated, String> {
    let setting = server.setting.as_str();
    let Some(in_force) = recorded_secret(ctx, setting) else {
        return Ok(Reinstated::Neither);
    };
    let held = Passwords {
        in_force,
        earlier: replaced_secret(ctx, setting),
    };
    let opened = match signed(client, &held.in_force).await {
        Err(_) => return Ok(Reinstated::Unsaid),
        Ok(Some(_)) => {
            server.hand_upstream(ctx, &held.in_force)?;
            None
        }
        Ok(None) => {
            let Some(earlier) = &held.earlier else {
                return Ok(Reinstated::Neither);
            };
            match signed(client, earlier).await {
                Err(_) => return Ok(Reinstated::Unsaid),
                Ok(None) => return Ok(Reinstated::Neither),
                Ok(Some(opened)) => {
                    set(ctx, server, client, (&held, earlier.as_str())).await?;
                    Some(opened)
                }
            }
        }
    };
    let still_open = proven(server, client, &held, opened).await?;
    forgotten(ctx, setting);
    taken_now(ctx, setting);
    Ok(Reinstated::Set { still_open })
}

/// Set the password in force on `server`, which takes `earlier`. The one in force is
/// on record as refused until the server is seen to take it, and its adapter is left
/// holding that one whatever came of it.
async fn set(
    ctx: &Ctx,
    server: &MediaServer,
    client: &dyn source::Fills,
    (held, earlier): (&Passwords, &str),
) -> Result<(), String> {
    refused_now(ctx, &server.setting);
    server.hand_upstream(ctx, earlier)?;
    let given = client.replace_admin_password(&held.in_force).await;
    server.hand_upstream(ctx, &held.in_force)?;
    given.map_err(|failure| {
        format!(
            "{} takes the earlier password and was not seen to take the one in force in its \
             place: {}. Nothing recorded was changed, and running this again goes on from here",
            server.name(),
            held.withheld(&failure)
        )
    })
}

/// That `server` refuses the earlier password and takes the one in force, and what is still
/// signed in from before, `opened` being the sign-in the earlier one was given here.
///
/// # Errors
///
/// Which of the two did not hold, or was not said.
async fn proven(
    server: &MediaServer,
    client: &dyn source::Fills,
    held: &Passwords,
    opened: Option<Signed>,
) -> Result<Option<String>, String> {
    let name = server.name();
    let ended = match &opened {
        Some(opened) => client.standing(opened).await.is_ok_and(|stands| !stands),
        None => true,
    };
    let unproven = |failure: Failure| {
        format!(
            "{name} did not say which password it takes now: {}",
            held.withheld(&failure)
        )
    };
    let is_open = match &held.earlier {
        Some(earlier) => signed(client, earlier).await.map_err(unproven)?.is_some(),
        None => false,
    };
    if is_open {
        return Err(format!(
            "{name} still takes the earlier password, which must not open anything any more"
        ));
    }
    let Some(administrator) = signed(client, &held.in_force).await.map_err(unproven)? else {
        return Err(format!(
            "{name} does not take the password in force after it was set"
        ));
    };
    let others = client.sessions(&administrator.id).await.map(|sessions| {
        sessions
            .into_iter()
            .filter(|one| one.device_id != crate::PRODUCT)
            .map(|one| format!("{} ({})", one.device, one.client))
            .collect::<Vec<String>>()
    });
    Ok(still_open(name, ended, others.ok().as_deref()))
}

/// What is said of the sign-ins `name` was not seen to have ended: `others` the devices
/// signed in as its administrator, where it said, and `is_ended` whether the one the
/// earlier password was given has.
fn still_open(name: &str, is_ended: bool, others: Option<&[String]>) -> Option<String> {
    let account = MEDIA_SERVER_ADMIN_USER;
    match others {
        Some([]) if is_ended => None,
        Some(others) if !others.is_empty() => Some(format!(
            "{name} still has these signed in as {account}: {}. Sign them out in {name} itself \
             where you do not know them",
            others.join(", ")
        )),
        _ => Some(format!(
            "{name} did not show that it ended what was signed in as {account} before. Look in \
             {name} itself at the devices signed in to {account}, and sign out the ones you do \
             not know"
        )),
    }
}

/// The sign-in `client` gives its administrator for `password`, or nothing where it takes
/// another.
async fn signed(client: &dyn source::Fills, password: &str) -> Result<Option<Signed>, Failure> {
    client
        .whoever(MEDIA_SERVER_ADMIN_USER, password, crate::PRODUCT)
        .await
}
