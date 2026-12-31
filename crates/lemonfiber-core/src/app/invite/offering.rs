//! Writing down that an account was offered, and making the account one that can be claimed.
//!
//! Apart from the errand because these are the two writes every offer ends in, whichever
//! way it came: a new account, an expired one offered again, and a reset. **Both happen
//! before the offer is handed back**, and a failure at either refuses it. The message the
//! operator is about to send promises a window and an account somebody can sign in to, and
//! an offer this program did not write down is one no sweep ever takes back.

use crate::app::Ctx;
use crate::error::Problem;
use crate::instant::Instant;
use crate::invitation::{closed, Offer, Offers, Seen, RECORD};
use crate::model::LimitStands;
use crate::ports::service::{Allowed, Member};

use super::holding::{self, Beside, Kept};
use super::standing::Held;

/// Write down that this account is being offered now, before it holds the password it is
/// offered with, and when that was.
///
/// Written into the record as it stands on disk. Offers no longer out are taken off it only
/// where the household was read: a media server that did not answer has closed nothing. A
/// record this program cannot read is not one it writes over.
///
/// `made` says that this run made the account. One that was there stays what an offer still on
/// record says of it.
///
/// # Errors
///
/// What `refused` says of the account's name, where it cannot be written down.
pub(super) fn begun(
    ctx: &Ctx,
    held: &Held,
    (member, made): (&Member, bool),
    refused: fn(&str) -> Problem,
) -> Result<Instant, Box<Problem>> {
    let now = ctx.stamp();
    let seen = held.household.as_ref().map(|household| Seen {
        household,
        offers: &held.offers,
    });
    crate::app::record::changed(ctx, RECORD, &mut |offers: &mut Offers| {
        if let Some(seen) = &seen {
            closed(offers, seen, now);
        }
        offers.making.remove(&member.name.to_lowercase());
        let before = offers.get(&member.id).is_some_and(|before| before.made);
        let offer = Offer {
            made: made || before,
            ..Offer::begun(now)
        };
        offers.insert(member.id.clone(), offer);
    })
    .map(|()| now)
    .map_err(|_| Box::new(refused(&member.name)))
}

/// Write down that the account of `member` is as it was offered, so the offer stands.
///
/// # Errors
///
/// Where the record cannot be read or written.
pub(super) fn settled(ctx: &Ctx, member: &Member) -> Result<(), Box<Problem>> {
    crate::app::record::changed(ctx, RECORD, &mut |offers: &mut Offers| {
        if let Some(offer) = offers.get_mut(&member.id) {
            offer.unfinished = false;
        }
    })
}

/// Put `before`, what was on record of `member` before [`begun`], back on it, where nothing was
/// done at the media server since.
pub(super) fn as_it_was(ctx: &Ctx, member: &Member, before: Option<&Offer>) {
    let _ = crate::app::record::changed(ctx, RECORD, &mut |offers: &mut Offers| {
        match before {
            Some(before) => offers.insert(member.id.clone(), before.clone()),
            None => offers.remove(&member.id),
        };
    });
}

/// Write down that an account called `name` is about to be made, or that it is not any more.
///
/// Before the call that makes it: where the answer to that never comes, the account may be
/// there all the same, and this is what has the operator told of it.
///
/// # Errors
///
/// Where the record cannot be read or written.
pub(super) fn making(ctx: &Ctx, name: &str, begins: bool) -> Result<(), Box<Problem>> {
    let now = ctx.stamp();
    let name = name.to_lowercase();
    crate::app::record::changed(ctx, RECORD, &mut |offers: &mut Offers| {
        if begins {
            offers.making.insert(name.clone(), now);
        } else {
            offers.making.remove(&name);
        }
    })
}

/// Make the account one its person can claim, bounded against guessing, and narrowed to
/// what was chosen, and answer what it may watch then.
///
/// One that was switched off before is switched off again where this is refused.
///
/// # Errors
///
/// Where the media server will not write it: said as a refusal to narrow where anything
/// was chosen, since that is what the operator asked for, and otherwise as a refusal to
/// ready the account. Where it does not hold what was chosen afterwards, or that cannot be
/// read. `new` says which account a refusal to narrow leaves behind.
pub(super) async fn guarded(
    server: &dyn crate::ports::service::Household,
    member: &Member,
    allowed: Option<&Allowed>,
    new: bool,
) -> Result<Kept, Box<crate::error::Problem>> {
    let Some(allowed) = allowed else {
        return match server.claimable(&member.id, &Allowed::default()).await {
            Ok(()) => Ok(Kept::as_asked(member.access.clone())),
            Err(_) => Err(Box::new(unguarded(&member.name))),
        };
    };
    let refusal = match holding::written(server, member, allowed, Beside::Claimable).await {
        Ok(kept) if kept.stands == LimitStands::AsAsked => return Ok(kept),
        Ok(kept) => super::allowing::does_not_stand(&member.name, &kept.not_held, new),
        Err(_) => super::allowing::would_not_allow(&member.name, new),
    };
    if member.access.disabled {
        let _ = server.suspend(&member.id).await;
    }
    Err(Box::new(refusal))
}

/// Said where the offer could not be written down.
pub(super) fn unrecorded(name: &str) -> crate::error::Problem {
    crate::error::Problem::new(
        crate::error::codes::invite::UNRECORDED,
        format!(
            "when {name} was offered an account could not be written down, so it was not offered"
        ),
        "An invitation runs out a set time after it is offered, and lemonfiber takes back only \
         the ones it wrote down, so this one would have stood open until somebody noticed",
        crate::error::Remedy::new(
            "Check the configuration directory can be written, then run this again",
        ),
    )
}

/// Said where the account could not be made one its person can claim.
pub(super) fn unguarded(name: &str) -> crate::error::Problem {
    crate::error::Problem::new(
        crate::error::codes::invite::UNGUARDED,
        format!("the media server would not ready {name}'s account to be claimed"),
        "An account is offered switched on, with a limit on wrong passwords, and the media \
         server would not write either",
        crate::error::Remedy::new("Check the media server is running, then run this again"),
    )
}

#[cfg(test)]
mod tests;
