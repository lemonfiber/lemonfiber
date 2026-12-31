//! Inviting somebody whose account a service outside the stack holds.
//!
//! There is no password to give and no page to choose one on: the media server is shared with
//! the account they have there, and they accept it there. The offer is written down and runs out
//! as every other does, and whether it was taken up is that service's to say.

use lemonfiber_contract::capabilities::identity::source;

use super::holding::Kept;
use super::standing::Held;
use super::{making, offering, refusals};
use crate::app::Ctx;
use crate::error::Problem;
use crate::model::InvitationEntry;
use crate::ports::service::{Allowed, Member};

/// Share the media server with `name`, or offer the share `already` out for them again, allowed
/// what is `allowed` where anything was chosen.
///
/// # Errors
///
/// Where it cannot be written down, and where the media server will not share or will not hold
/// the account to what was chosen. A share this made is taken back then, and one that was there
/// is left with the offer it had, or with none.
pub(super) async fn shared(
    ctx: &Ctx,
    server: &dyn source::Fills,
    held: &Held,
    (name, already): (&str, Option<Member>),
    allowed: Option<&Allowed>,
) -> Result<(Member, Kept), Box<Problem>> {
    if let Some(member) = already {
        offering::begun(ctx, held, (&member, false), refusals::would_not_renew)?;
        let kept = match offering::guarded(server, &member, allowed, false).await {
            Ok(kept) => kept,
            Err(refusal) => {
                offering::as_it_was(ctx, &member, held.offers.get(&member.id));
                return Err(refusal);
            }
        };
        offering::settled(ctx, &member)?;
        return Ok((member, kept));
    }
    let member = making::account(ctx, server, name, None).await?;
    match readied(ctx, server, held, &member, allowed).await {
        Ok(kept) => Ok((member, kept)),
        Err(refusal) => Err(Box::new(
            making::undone(server, &member, *refusal, making::Left::Shared).await,
        )),
    }
}

/// What an invitation hands out for an account held at `host`, shared with already where
/// `shared_before`: neither a link nor a code.
pub(super) fn entry(host: String, shared_before: bool) -> InvitationEntry {
    InvitationEntry {
        own_account: Some(host),
        shared_before,
        ..InvitationEntry::default()
    }
}

/// The offer on the share just made, dated and held to what was chosen.
async fn readied(
    ctx: &Ctx,
    server: &dyn source::Fills,
    held: &Held,
    member: &Member,
    allowed: Option<&Allowed>,
) -> Result<Kept, Box<Problem>> {
    offering::begun(ctx, held, (member, true), offering::unrecorded)?;
    let kept = offering::guarded(server, member, allowed, true).await?;
    offering::settled(ctx, member)?;
    Ok(kept)
}
