//! A password exchanged for a session: the machine's own, a member's, or one chosen at a
//! claim.

use std::net::IpAddr;
use std::time::{Duration, SystemTime};

use super::attempts::{Door, Ticket};
use super::caller::signing_in_at;
use super::claiming::claimed;
use super::household::{named, opened, standing};
use super::refused::{choose_first, no_session, not_the_password, reset_unfinished, short_choice};
use super::sessions::{Admitted, Opened};
use super::Caller;
use crate::app::members::Stands;
use crate::app::targets::connected::shut;
use crate::app::Ctx;
use crate::error::Problem;
use crate::ports::random::Random;
use crate::ports::service::Household;
use crate::screening::changing;

/// How many unpredictable bytes name one sign-in at the media server.
const DEVICE_BYTES: usize = 16;

/// What a caller offers at the door.
#[derive(Clone, PartialEq, Eq)]
pub struct Offered {
    /// Who they say they are; absent from the operator, who signs in with the machine's
    /// own password.
    pub name: Option<String>,
    /// The claim token an invitation's join link carries, where this is a claim.
    pub claim: Option<String>,
    /// The address the request came from, where it came over a socket.
    pub peer: Option<IpAddr>,
}

impl std::fmt::Debug for Offered {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Offered")
            .field("name", &self.name)
            .field("claiming", &self.claim.is_some())
            .field("peer", &self.peer)
            .finish()
    }
}

/// What the asker is asked for the password they offer.
pub const PASSWORD: &str = "password";

/// The session `offered` opens, with the password the asker gives.
pub(super) async fn signed_in(ctx: &Ctx, offered: &Offered) -> Result<Admitted, Box<Problem>> {
    let password = ctx.asking.secret(PASSWORD);
    if offered.claim.is_some() && password.chars().count() < crate::admission::LEAST {
        return Err(short_choice());
    }
    let admitting = &ctx.admitting;
    let now = ctx.seams.clock.now();
    let ticket = admitting
        .attempts
        .taken(offered.peer, offered.name.as_deref(), now)
        .await
        .map_err(Caller::held)?;
    let random = ctx.seams.random.as_ref();
    let server = signing_in_at(ctx);
    let (who, name) = if offered.claim.is_some() && shut(ctx) {
        return Err(changing());
    } else if let Some(secret) = offered.claim.as_deref() {
        let name = offered.name.as_deref().unwrap_or_default();
        let (signed, name) = claimed(ctx, name, secret, &password).await?;
        let door = Door::Member(name.to_lowercase());
        admitting.attempts.right(&ticket, door, now).await;
        (Opened::Member(signed), Some(name))
    } else {
        let (who, door) = whoever(ctx, offered.name.as_deref(), &password, &ticket, random)
            .await?
            .ok_or_else(not_the_password)?;
        admitting.attempts.right(&ticket, door, now).await;
        let name = match &who {
            Opened::Member(signed) => Some(
                named(ctx, &signed.id)
                    .await
                    .ok_or_else(Caller::unconfirmed)?,
            ),
            Opened::Operator(_) => None,
        };
        (who, name)
    };
    let at = match &who {
        Opened::Member(_) => server?,
        Opened::Operator(_) => None,
    };
    admitting
        .sessions
        .opened_at(random, now, (who, at))
        .await
        .map(|opened| opened.called(name))
        .ok_or_else(no_session)
}

/// Who a name and a password prove somebody to be: the machine's own password first, then
/// the household, each only where the ticket leaves its door open.
///
/// # Errors
///
/// Where they proved an account's password and are not let in with it all the same.
async fn whoever(
    ctx: &Ctx,
    name: Option<&str>,
    password: &str,
    ticket: &Ticket,
    random: &dyn Random,
) -> Result<Option<(Opened, Door)>, Box<Problem>> {
    if ticket.operator {
        if let Some(held) = super::credential_now(ctx).await {
            let typed = password.to_owned();
            let proved = tokio::task::spawn_blocking(move || held.verifies(&typed).then_some(held))
                .await
                .ok()
                .flatten();
            if let Some(held) = proved {
                return Ok(Some((Opened::Operator(held), Door::Operator)));
            }
        }
    }
    let Some((door, name)) = ticket.member.clone().zip(name) else {
        return Ok(None);
    };
    if shut(ctx) {
        return Err(changing());
    }
    if password.is_empty() {
        return Ok(None);
    }
    let Some(household) = opened(ctx).await else {
        return Ok(None);
    };
    let opened = member_signed_in(ctx, household.as_ref(), name, password, random).await?;
    Ok(opened.map(|opened| (opened, door)))
}

/// A fresh name for one sign-in at the media server.
pub(super) fn device(random: &dyn Random) -> Option<String> {
    random
        .bytes(DEVICE_BYTES)
        .map(|bytes| crate::secret::render(&bytes))
}

/// A member signed in at the household, where they are in it.
///
/// Whoever proves the password of an account whose invitation nobody took up holds a one-time
/// code, and is sent to choose a password first; where a reset of it was not finished they hold
/// an earlier one, and are sent to whoever finishes it. Either is said only here, once the
/// password proved right, so nobody learns from it that an account exists.
async fn member_signed_in(
    ctx: &Ctx,
    household: &dyn Household,
    name: &str,
    password: &str,
    random: &dyn Random,
) -> Result<Option<Opened>, Box<Problem>> {
    let Some(device) = device(random) else {
        return Ok(None);
    };
    let Ok(Some(signed)) = household.whoever(name, password, &device).await else {
        return Ok(None);
    };
    match standing(ctx, &signed.id).await {
        Stands::In => Ok(Some(Opened::Member(signed))),
        Stands::RanOut => Ok(None),
        Stands::OnlyInvited => Err(choose_first()),
        Stands::Unfinished => Err(reset_unfinished()),
        Stands::NotKnown => Err(Caller::unconfirmed()),
    }
}

/// Whether `password` is the machine's own, counted as an answer from `peer`.
pub(crate) async fn proves_the_operator(
    ctx: &Ctx,
    password: &str,
    peer: Option<IpAddr>,
    now: SystemTime,
) -> Result<bool, Duration> {
    let attempts = &ctx.admitting.attempts;
    let ticket = attempts.taken(peer, None, now).await?;
    let Some(held) = super::credential_now(ctx).await.filter(|_| ticket.operator) else {
        return Ok(false);
    };
    let typed = password.to_owned();
    let proved = tokio::task::spawn_blocking(move || held.verifies(&typed))
        .await
        .unwrap_or(false);
    if proved {
        attempts.right(&ticket, Door::Operator, now).await;
    }
    Ok(proved)
}

/// Ask for the operator's password and prove it, counted as an answer from `peer`.
///
/// # Errors
///
/// A [`Problem`] where the password answered is not the operator's, or where too many
/// wrong ones were answered from `peer` and it is held for a while.
pub(crate) async fn operator_proven(ctx: &Ctx, peer: Option<IpAddr>) -> Result<(), Box<Problem>> {
    let password = ctx.asking.secret(PASSWORD);
    match proves_the_operator(ctx, &password, peer, ctx.seams.clock.now()).await {
        Ok(true) => Ok(()),
        Ok(false) => Err(not_the_password()),
        Err(left) => Err(Caller::held(left)),
    }
}

/// Whether `password` is member `id`'s, counted as an answer from `peer`.
pub(crate) async fn proves_the_member(
    ctx: &Ctx,
    id: &str,
    password: &str,
    peer: Option<IpAddr>,
    now: SystemTime,
) -> Result<bool, Duration> {
    let Some(name) = named(ctx, id).await else {
        return Ok(false);
    };
    let attempts = &ctx.admitting.attempts;
    let ticket = attempts.taken(peer, Some(&name), now).await?;
    let random = ctx.seams.random.as_ref();
    let proved = match whoever(ctx, Some(&name), password, &ticket, random).await {
        Ok(Some((Opened::Member(signed), door))) if signed.id == id => Some(door),
        _ => None,
    };
    let Some(door) = proved else {
        return Ok(false);
    };
    attempts.right(&ticket, door, now).await;
    Ok(true)
}

#[cfg(test)]
mod tests;
