//! The password in force set again on a media server that takes the one before it.

use lemonfiber_contract::capabilities::identity::source;

use super::pending::forgotten;
use crate::app::targets::{recorded_secret, refused_now, replaced_secret, taken_now, MediaServer};
use crate::app::Ctx;
use crate::config::store::{withheld_text, REDACTED};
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

/// The account the server is administered as, with the password in force and the one before it
/// where one is kept, neither password ever said.
struct Passwords {
    account: String,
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

    /// The sign-in `client` gives the account for `password`, or nothing where it takes
    /// another.
    async fn signed(
        &self,
        client: &dyn source::Fills,
        password: &str,
    ) -> Result<Option<Signed>, Failure> {
        client
            .whoever(&self.account, password, crate::PRODUCT)
            .await
    }
}

/// The password in force set again on `server`, asked through `client`.
///
/// # Errors
///
/// What stopped it, in the operator's words.
pub(crate) async fn reinstated(
    ctx: &Ctx,
    server: &MediaServer,
    client: &dyn source::Fills,
) -> Result<Reinstated, String> {
    let setting = server.setting.as_str();
    let recorded = server.administrator().zip(recorded_secret(ctx, setting));
    let Some((account, in_force)) = recorded else {
        return Ok(Reinstated::Neither);
    };
    let held = Passwords {
        account: account.to_owned(),
        in_force,
        earlier: replaced_secret(ctx, setting),
    };
    let opened = match held.signed(client, &held.in_force).await {
        Err(_) => return Ok(Reinstated::Unsaid),
        Ok(Some(_)) => {
            server.hand_upstream(ctx, &held.in_force)?;
            None
        }
        Ok(None) => {
            let Some(earlier) = &held.earlier else {
                return Ok(Reinstated::Neither);
            };
            match held.signed(client, earlier).await {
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

/// The password in force given to `server`, which takes `earlier`.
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

/// What is still signed in from before on `server`, proven to refuse the earlier password and
/// take the one in force, `opened` being the sign-in the earlier one was given.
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
        Some(earlier) => held
            .signed(client, earlier)
            .await
            .map_err(unproven)?
            .is_some(),
        None => false,
    };
    if is_open {
        return Err(format!(
            "{name} still takes the earlier password, which must not open anything any more"
        ));
    }
    let Some(administrator) = held
        .signed(client, &held.in_force)
        .await
        .map_err(unproven)?
    else {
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
    Ok(still_open(
        (name, &held.account),
        ended,
        others.ok().as_deref(),
    ))
}

/// What is said of the sign-ins `name` was not seen to have ended: `others` the devices
/// signed in as its administrator, where it said, and `is_ended` whether the one the
/// earlier password was given has.
fn still_open(
    (name, account): (&str, &str),
    is_ended: bool,
    others: Option<&[String]>,
) -> Option<String> {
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
