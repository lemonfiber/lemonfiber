//! Somebody choosing the password of the account they were invited with, from the app.
//!
//! The decline service makes every claim, one at a time, so of the page and the app exactly
//! one succeeds. What it is asked here is asked with the invitation's own secret, and only
//! that secret earns an answer that says more than that no such invitation is open.

use lunarlight_token::{HASH_PREFIX, Hash};

use super::household::opened;
use super::refused::{claimed_already, not_open, short_choice, unanswered, unheard};
use super::signing_in::device;
use crate::app::Ctx;
use crate::app::invite::declining;
use crate::error::Problem;
use crate::invitation::on_record;
use crate::ports::service::{Claiming, Declining, Household, Member, Signed};

/// The member `secret` was meant for, called `name`, signed in with the `password` they chose,
/// and the name their account has.
///
/// # Errors
///
/// Why nothing was chosen, or that it was and the sign-in after it did not come through.
pub(super) async fn claimed(
    ctx: &Ctx,
    name: &str,
    secret: &str,
    password: &str,
) -> Result<(Signed, String), Box<Problem>> {
    let declining = declining::here(ctx).await.ok_or_else(unanswered)?;
    let hash = Hash::of(secret);
    let offers = on_record(ctx).map_err(|_| unanswered())?;
    let offered = offers
        .iter()
        .find(|(_, offer)| {
            let kept = offer.claim.as_deref().unwrap_or_default();
            Hash::read(&format!("{HASH_PREFIX}{kept}")).is_ok_and(|kept| kept == hash)
        })
        .map(|(id, _)| id.as_str());
    let Some(id) = offered else {
        return Err(match used(declining.as_ref(), &hash).await {
            Some(true) => claimed_already(),
            Some(false) => not_open(),
            None => unanswered(),
        });
    };
    let household = opened(ctx).await.ok_or_else(unanswered)?;
    let member = theirs(household.as_ref(), id, name).await?;
    match declining.claim(secret, password).await {
        Ok(Claiming::Claimed) => {}
        Ok(Claiming::Used) => return Err(claimed_already()),
        Ok(Claiming::NotOpen) => return Err(not_open()),
        Ok(Claiming::TooShort { .. }) => return Err(short_choice()),
        Ok(Claiming::Unchanged) => return Err(unanswered()),
        Err(_) => match used(declining.as_ref(), &hash).await {
            Some(true) => {}
            Some(false) | None => return Err(unheard()),
        },
    }
    signed_in(ctx, household.as_ref(), &member, password)
        .await
        .map(|signed| (signed, member.name))
        .ok_or_else(claimed_already)
}

/// The account `id`, where it is the one called `name`.
async fn theirs(household: &dyn Household, id: &str, name: &str) -> Result<Member, Box<Problem>> {
    household
        .household()
        .await
        .map_err(|_| unanswered())?
        .into_iter()
        .find(|member| member.id == id)
        .filter(|member| member.name.to_lowercase() == name.to_lowercase())
        .ok_or_else(not_open)
}

/// Whether somebody chose a password with the invitation whose secret `hash` is of, or began
/// to; nothing where the service does not say.
async fn used(declining: &dyn Declining, hash: &Hash) -> Option<bool> {
    let made = declining.claims().await.ok()?.claims;
    Some(made.iter().any(|claim| claim.token == hash.hex()))
}

/// `member` signed in with the `password` they just chose.
async fn signed_in(
    ctx: &Ctx,
    household: &dyn Household,
    member: &Member,
    password: &str,
) -> Option<Signed> {
    let device = device(ctx.seams.random.as_ref())?;
    household
        .whoever(&member.name, password, &device)
        .await
        .ok()
        .flatten()
        .filter(|signed| signed.id == member.id)
}
