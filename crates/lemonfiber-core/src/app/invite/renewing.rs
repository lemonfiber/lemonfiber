//! Giving an account that is already here a new password nobody is told.
//!
//! Every road that does it comes through here: an invitation offered again and a reset. What
//! is about to happen is written down before the account is touched, so a run cut off half-way
//! never leaves an account nobody can account for.

use lemonfiber_contract::capabilities::identity::source;

use super::declining::{Page, handed_over, not_handed_over};
use super::handing::{self, Drawn};
use super::joining::Secret;
use super::offering;
use super::standing::Held;
use crate::app::Ctx;
use crate::error::Problem;
use crate::invitation::SECONDS_TO_CLAIM;
use crate::ports::service::{Allowed, Declining, LockStanding, LockedOut, Member};

/// `member`'s account, holding what was `drawn` for it in place of any password it had, and
/// allowed what is `allowed` where anything was chosen. The secret that opens it comes back.
///
/// The service that answers invitations first forgets any offer it holds on the account, so what
/// it still had to do about that one never falls on the password given here. Where it does not
/// answer nothing is changed.
///
/// Every session of theirs at the media server ends with it, and so does every one here, which
/// asks the media server with it.
///
/// # Errors
///
/// Where it cannot be written down, and then nothing changed; where the media server will not
/// take the password; and where the service that answers invitations did not take this one.
pub(super) async fn renewed(
    ctx: &Ctx,
    server: &dyn source::Fills,
    held: &Held,
    member: &Member,
    allowed: Option<&Allowed>,
    (page, drawn): (&Page, &Drawn),
) -> Result<Secret, Box<Problem>> {
    let now = ctx.stamp();
    let mut reset_before = None;
    crate::accesses::noted(ctx, member, &mut |access| {
        reset_before = access.reset.replace(now);
    })?;
    let began = offering::begun(ctx, held, (member, false), super::refusals::would_not_renew)?;
    if handed_over(ctx, server, page, member).await.is_none() {
        offering::as_it_was(ctx, member, held.offers.get(&member.id));
        let _ = crate::accesses::noted(ctx, member, &mut |access| access.reset = reset_before);
        return Err(Box::new(super::declining::not_reached(&member.name)));
    }
    lifted(server, Some(page.service()), member).await;
    let until = began.later(SECONDS_TO_CLAIM);
    server
        .reset(&member.id, drawn.password(), false)
        .await
        .map_err(|_| Box::new(super::reissuing::would_not_reissue(&member.name, until)))?;
    offering::guarded(server, member, allowed, false).await?;
    let secret = handing::finished(ctx, server, member, began, drawn).await?;
    handed_over(ctx, server, page, member)
        .await
        .ok_or_else(|| Box::new(not_handed_over(&member.name)))?;
    Ok(secret)
}

/// Lift the hold the `declining` service has on `member`, where it has one, so the password
/// is given to the account as it is without it. A hold that cannot be read or lifted is left
/// for the reset to meet.
pub(super) async fn lifted(
    server: &dyn source::Fills,
    declining: Option<&dyn Declining>,
    member: &Member,
) {
    let aside = locked(declining, member).await.and_then(|lock| lock.aside);
    if let Some(aside) = aside {
        let _ = server.unhold(&member.id, &aside).await;
    }
}

/// The lock wrong passwords put on `member`'s account that is not over, as the `declining`
/// service has it: nothing where it has none, or cannot be asked. Until it has set anything
/// aside, the lock itself keeps the account switched off; from then on the account is switched
/// on, so one that is off again was switched off by somebody.
pub(super) async fn locked(
    declining: Option<&dyn Declining>,
    member: &Member,
) -> Option<LockedOut> {
    let held = declining?.locks().await.ok()?;
    held.locks
        .into_iter()
        .find(|lock| lock.account == member.id && lock.standing == LockStanding::Held)
}
