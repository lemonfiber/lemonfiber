//! lemonfiber's own account at the media server, which no number of wrong passwords may lock.
//!
//! Its password is drawn at random and nobody types it, so a limit protects nothing there and
//! lets anybody who reaches the server lock lemonfiber out of it.

use lemonfiber_contract::capabilities::identity::source;

use crate::app::members::is_lemonfibers_own;
use crate::app::targets::MediaServer;
use crate::app::Ctx;
use crate::ports::service::{Failure, Locks, Member};
use crate::seed::{unreached, State, Wiring, NOT_ANSWERING};

/// The minor of `identity.source` a limit can be taken off an account from.
const TAKEN_OFF_FROM: u32 = 5;

/// The limit taken off lemonfiber's own account on `server`, and nothing where it has none. An
/// adapter that cannot take it off, one that does not answer and an account that could not be
/// read are each said: with the limit on, anybody can still lock lemonfiber out.
pub(super) async fn seed_own_account(ctx: &Ctx, server: Option<&MediaServer>) -> Option<Wiring> {
    let server = server?;
    let minor = server.filler.declares(source::CAPABILITY, source::MAJOR)?;
    let state = if minor < TAKEN_OFF_FROM {
        cannot(server.name())
    } else if let Some(client) = server.identifying(ctx).await {
        taken_off(server.name(), client.as_ref(), ctx.dry_run).await?
    } else {
        State::Skipped {
            reason: NOT_ANSWERING.to_owned(),
        }
    };
    let connection = format!(
        "{}'s limit of wrong passwords on lemonfiber's own account, taken off",
        server.name()
    );
    Some(Wiring::settled(connection, state))
}

/// Said where the plugin of the server called `name` has no way to take a limit off.
fn cannot(name: &str) -> State {
    State::Unmatched {
        reason: format!(
            "wrong passwords can still lock lemonfiber out of {name} where that account has a \
             limit, which this version of {name}'s plugin cannot take off. Run: lemonfiber update"
        ),
    }
}

/// What taking the limit off lemonfiber's own account at the server called `name` came to, read
/// back from it.
async fn taken_off(name: &str, client: &dyn source::Fills, rehearsing: bool) -> Option<State> {
    let (own, wrong) = match limited(client).await {
        Ok(limited) => limited?,
        Err(failure) => return Some(unreached(&failure)),
    };
    if rehearsing {
        return Some(State::WouldWire {
            yours: Some(format!("locked after {wrong} wrong passwords")),
            ours: Some("never locked".to_owned()),
        });
    }
    match client.never_lock(&own.id).await {
        Ok(()) => {}
        Err(Failure::Unsupported { .. }) => {
            return Some(State::Unmatched {
                reason: format!(
                    "wrong passwords can still lock lemonfiber out of {name} for a while: {name} \
                     has no way to take that limit off one account"
                ),
            })
        }
        Err(failure) => return Some(unreached(&failure)),
    }
    let now = match ours(client).await {
        Ok(now) => now,
        Err(failure) => return Some(unreached(&failure)),
    };
    Some(match now {
        Some(now) if now.access.disabled => State::Failed {
            detail: format!(
                "the limit is off, and the account {} at {name} is still switched off. An \
                 administrator switches it on in {name} itself",
                now.name
            ),
        },
        Some(now) if matches!(now.locks, Some(Locks::After { .. })) => State::Failed {
            detail: format!("{name} still locks the account after wrong passwords"),
        },
        Some(_) => State::Wired,
        None => State::Failed {
            detail: format!("{name} does not show the account any more"),
        },
    })
}

/// lemonfiber's own account, with the number of wrong passwords it is locked after, where it
/// administers the server and has one.
async fn limited(client: &dyn source::Fills) -> Result<Option<(Member, u32)>, Failure> {
    let own = ours(client).await?;
    Ok(own.and_then(|own| match own.locks {
        Some(Locks::After { wrong }) if own.access.administrator => Some((own, wrong)),
        _ => None,
    }))
}

/// lemonfiber's own account as the server shows it.
async fn ours(client: &dyn source::Fills) -> Result<Option<Member>, Failure> {
    let household = client.household().await?;
    let own = |member: &Member| is_lemonfibers_own(&member.name);
    Ok(household.into_iter().find(own))
}

#[cfg(test)]
mod tests;
