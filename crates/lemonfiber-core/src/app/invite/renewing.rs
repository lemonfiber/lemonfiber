//! Giving an account that is already here a new password nobody is told.
//!
//! Every road that does it comes through here: an invitation offered again and a reset. What
//! is about to happen is written down before the account is touched, so a run cut off half-way
//! never leaves an account nobody can account for.

use lemonfiber_contract::capabilities::identity::source;

use super::declining::{handed_over, not_handed_over, Page};
use super::handing::{self, Drawn};
use super::joining::Secret;
use super::offering;
use super::standing::Held;
use crate::accesses::Last;
use crate::app::Ctx;
use crate::error::Problem;
use crate::invitation::SECONDS_TO_CLAIM;
use crate::ports::service::{Allowed, Declining, LockStanding, Member};

/// What became of the password an account had, where giving it another one was not finished.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Password {
    /// It is as it was: the media server was asked nothing yet.
    Kept,
    /// The media server was asked to put another in its place, and did not say that it did.
    NotKnown,
    /// Another is in its place.
    Gone,
}

impl Password {
    /// What is said of it.
    pub(super) const fn said(self) -> &'static str {
        match self {
            Self::Kept => "The password they had was not changed.",
            Self::NotKnown => "The password they had may have stopped working.",
            Self::Gone => "The password they had no longer works.",
        }
    }

    /// `why` a new way in was not finished, with this having become of the password.
    pub(super) const fn after(self, why: Box<Problem>) -> Unfinished {
        Unfinished {
            why,
            password: self,
        }
    }
}

/// A new way in that was not finished.
#[derive(Debug)]
pub(super) struct Unfinished {
    /// Why.
    pub(super) why: Box<Problem>,
    /// What became of the password the account had.
    pub(super) password: Password,
}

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
/// `last` is when it was last given a password as whoever agreed to this read it. It is compared
/// again as this is written down, held from the reading to the writing: of two that were agreed
/// to on one reading, the second changes nothing.
///
/// # Errors
///
/// With what became of the password it had. Where it cannot be written down or was given a
/// password since `last`, and then nothing changed; where the media server will not
/// take the password; and where the service that answers invitations did not take this one.
pub(super) async fn renewed(
    ctx: &Ctx,
    server: &dyn source::Fills,
    held: &Held,
    member: &Member,
    allowed: Option<&Allowed>,
    (page, drawn): (&Page, &Drawn),
    last: Option<Last>,
) -> Result<Secret, Unfinished> {
    let now = ctx.stamp();
    let mut reset_before = None;
    let mut moved = false;
    crate::accesses::noted(ctx, member, &mut |access| {
        moved = last.is_some_and(|last| last != access.last());
        if !moved {
            reset_before = access.reset.replace(now);
        }
    })
    .map_err(|why| Password::Kept.after(why))?;
    if moved {
        let why = super::reissuing::given_since(&member.name);
        return Err(Password::Kept.after(Box::new(why)));
    }
    let began = offering::begun(ctx, held, (member, false), super::refusals::would_not_renew)
        .map_err(|why| Password::Kept.after(why))?;
    if handed_over(ctx, server, page, member).await.is_none() {
        offering::as_it_was(ctx, member, held.offers.get(&member.id));
        let _ = crate::accesses::noted(ctx, member, &mut |access| access.reset = reset_before);
        let why = super::declining::not_reached(&member.name);
        return Err(Password::Kept.after(Box::new(why)));
    }
    lifted(server, Some(page.service()), member).await;
    let until = began.later(SECONDS_TO_CLAIM);
    server
        .reset(&member.id, drawn.password(), false)
        .await
        .map_err(|_| {
            let why = super::reissuing::would_not_reissue(&member.name, until);
            Password::NotKnown.after(Box::new(why))
        })?;
    let gone = |why| Password::Gone.after(why);
    let and_said = |mut why: Box<Problem>| {
        why.meaning.push_str(
            ". Whatever password the account had no longer works, and nobody was told another one",
        );
        gone(why)
    };
    offering::guarded(server, member, allowed, false)
        .await
        .map_err(and_said)?;
    let secret = handing::finished(ctx, server, member, began, drawn)
        .await
        .map_err(and_said)?;
    handed_over(ctx, server, page, member)
        .await
        .ok_or_else(|| gone(Box::new(not_handed_over(&member.name))))?;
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
    let locks = match declining {
        Some(declining) => declining.locks().await.map(|held| held.locks),
        None => return,
    };
    let aside = locks.unwrap_or_default().into_iter().find_map(|lock| {
        (lock.account == member.id && lock.standing == LockStanding::Held)
            .then_some(lock.aside)
            .flatten()
    });
    if let Some(aside) = aside {
        let _ = server.unhold(&member.id, &aside).await;
    }
}
