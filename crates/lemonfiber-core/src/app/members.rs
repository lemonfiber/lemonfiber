//! The household a member signs in against, as the stack holds it at that moment, and
//! how whoever holds an account stands with it.
//!
//! The web surface checks a member's name and password with the media server, and
//! asks it again on every call whether that member's account still stands. Both
//! questions go to the household the stack holds when they are asked: a stack seeded
//! after the surface started, or one whose admin password was minted again, is
//! answered by what it holds now rather than by what it held at start.

use std::sync::Arc;

use super::{record, Ctx};
use crate::accesses::{self, taken_up, TakenUp};
use crate::invitation::{on_record, Offer, Offers, RECORD};
use crate::ports::service::Household;

/// The media server's household, opened from what the stack holds now.
///
/// Nothing where the stack's manifest cannot be read, where it runs no media server,
/// or where that server cannot be asked over its contracts. Each of those is a stack
/// with no household to ask, and a member is refused rather than admitted on it.
pub async fn household(ctx: &Ctx) -> Option<Arc<dyn Household>> {
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok()?;
    let identity: Arc<dyn Household> = super::targets::identity(ctx, &manifest).await?;
    Some(identity)
}

/// How somebody who proved an account's password stands with the household.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stands {
    /// They are in it.
    In,
    /// They were invited and nobody chose a password yet, so what they proved is a one-time
    /// code.
    OnlyInvited,
    /// A new way in to their account was begun and not finished, so what they proved is a
    /// password it had before.
    Unfinished,
    /// They were invited, and the invitation ran out before anybody took it up.
    RanOut,
    /// It could not be told.
    NotKnown,
}

/// Whether `name` is the account lemonfiber itself signs in to the media server as: the one it
/// made there where the server is one it is connected to, nobody's until it is let in, and the
/// one it sets its own server up with otherwise, a server that takes its place again included.
#[must_use]
pub(crate) fn is_lemonfibers_own(ctx: &Ctx, name: &str) -> bool {
    let connected = super::targets::connected::recorded(ctx).ok().flatten();
    let own = match &connected {
        Some(theirs) if !theirs.returning => theirs.account.as_ref().map(|own| own.name.as_str()),
        _ => Some(crate::config::MEDIA_SERVER_ADMIN_USER),
    };
    own.is_some_and(|own| own.eq_ignore_ascii_case(name))
}

/// How whoever holds account `id` stands with the household now.
///
/// Somebody who was invited is in it once a password of their own was chosen on the account.
/// That is read from what the decline service recorded of this very invitation, and otherwise
/// from what is on record and what the media server says of its passwords. Where a service
/// outside the stack holds the accounts, it is what that service says. A member seen in
/// is judged against their invitation no more, so it is closed here.
pub async fn stands(ctx: &Ctx, id: &str) -> Stands {
    let Ok(offers) = on_record(ctx) else {
        return Stands::NotKnown;
    };
    let Some(offer) = offers.get(id) else {
        return Stands::In;
    };
    if offer.unfinished && super::targets::accounts_outside(ctx).is_none() {
        return Stands::Unfinished;
    }
    let stands = if chose_with(ctx, offer).await {
        Stands::In
    } else {
        taken_up_by_now(ctx, id, offer).await
    };
    if stands == Stands::In && !ctx.dry_run {
        let _ = record::changed(ctx, RECORD, &mut |held: &mut Offers| {
            held.retain(|one, held| one != id || held != offer);
        });
    }
    stands
}

/// Whether the decline service finished a claim made with the secret of `offer`.
async fn chose_with(ctx: &Ctx, offer: &Offer) -> bool {
    let Some(secret) = &offer.claim else {
        return false;
    };
    let Some(declining) = super::invite::declining::here(ctx).await else {
        return false;
    };
    declining.claims().await.is_ok_and(|made| {
        made.claims
            .iter()
            .any(|claim| claim.finished && claim.token == secret.as_str())
    })
}

/// How account `id` stands by everything known of it since `offer` was made.
async fn taken_up_by_now(ctx: &Ctx, id: &str, offer: &Offer) -> Stands {
    let Some(server) = household(ctx).await else {
        return Stands::NotKnown;
    };
    let Ok(accounts) = server.household().await else {
        return Stands::NotKnown;
    };
    let Some(member) = accounts.iter().find(|account| account.id == id) else {
        return Stands::NotKnown;
    };
    let lapsed = offer.lapses <= ctx.stamp();
    if super::targets::accounts_outside(ctx).is_some() {
        return match (member.claimed, lapsed) {
            (true, _) => Stands::In,
            (false, true) => Stands::RanOut,
            (false, false) => Stands::OnlyInvited,
        };
    }
    let changed = server.passwords_changed(offer.offered).await.ok();
    let held = accesses::on_record(ctx);
    judged(
        taken_up(member, offer.offered, &held, changed.as_ref()),
        lapsed,
    )
}

/// How somebody stands whose invitation was `taken_up` that far, and has `lapsed` by now.
const fn judged(taken_up: TakenUp, lapsed: bool) -> Stands {
    match taken_up {
        TakenUp::Yes(chosen) if chosen.finished => Stands::In,
        TakenUp::Yes(_) | TakenUp::NotKnown => Stands::NotKnown,
        TakenUp::No if lapsed => Stands::RanOut,
        TakenUp::No => Stands::OnlyInvited,
    }
}

#[cfg(test)]
mod tests;
