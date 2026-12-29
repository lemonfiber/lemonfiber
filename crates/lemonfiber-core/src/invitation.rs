//! What an invitation is, and when it has run out.
//!
//! An invitation is an account with no password on it: made by the operator, claimed by
//! whoever sets the first password, and taken back if nobody does. The account itself is
//! the media server's; **that it was offered, and when**, is written down here.
//!
//! **Only an account this program wrote down offering is an invitation.** The household is
//! the media server's, and an account with no password on it may be one somebody made there
//! by hand, or a member's who took their password off. Those are theirs: they are never
//! dated here, never run out and are never taken back, and the operator is told about them.
//! A record that cannot be read names nobody, and so takes nothing back.
//!
//! **What the media server remembers can only keep an account.** Its record says when a
//! password moved on an account. One that moved after the offer was made means somebody has
//! had the account since, so it is no longer the one that was offered.
//!
//! **What running out costs depends on whose account it is.** An offer nobody ever took
//! up is an account with nothing on it, and it is removed. An account somebody has been
//! in — reset, and not claimed again in time — holds what they watched, and removing it
//! would take that with it; so it is switched off instead, and kept for a reissue to
//! switch back on.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::instant::Instant;
use crate::ports::service::{Invited, Member};

/// How long an invitation stands before it is withdrawn.
pub(crate) const HOURS_TO_CLAIM: i64 = 48;

/// How far back the server's record is read for passwords moved since an offer.
///
/// Longer than [`HOURS_TO_CLAIM`], because the offers judged against it are the ones
/// already past their window.
pub(crate) const HOURS_OF_RECORD: i64 = 24 * 30;

/// How long after an offer is written down its account may still be changing, in seconds: a
/// reset is written down first and takes the password off after.
const SECONDS_TO_SETTLE: u64 = 5 * 60;

pub(crate) use crate::config::paths::INVITATIONS as RECORD;

/// What this program offered, by the account it offered it on.
pub(crate) type Offers = BTreeMap<String, Offer>;

/// Every offer on record, none where there is no record.
///
/// # Errors
///
/// Where the record is there and cannot be read: what it holds is then not known, and nobody
/// is taken back or called open on it.
pub(crate) fn on_record(ctx: &crate::app::Ctx) -> Result<Offers, Box<crate::error::Problem>> {
    crate::app::record::read(crate::app::targets::beside_env(ctx, RECORD).as_deref())
}

/// One offer, as this program recorded making it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Offer {
    /// When it was offered.
    #[serde(deserialize_with = "crate::instant::kept")]
    pub(crate) offered: Instant,
    /// When it runs out.
    #[serde(deserialize_with = "crate::instant::kept")]
    pub(crate) lapses: Instant,
    /// The hash of the token its decline address carries, where the stack runs the
    /// decline service. The token itself went out on the invitation and is kept
    /// nowhere, so a copy of this record declines nobody.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) decline: Option<lemonfiber_sidecar::TokenHash>,
    /// The hash of the claim token its join link carries. The token went out on the
    /// invitation and is kept nowhere, so a copy of this record claims nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) claim: Option<lemonfiber_sidecar::TokenHash>,
    /// Whether its account may not hold the password it is offered with yet: written down
    /// first and not dated again since. Nobody has taken up an offer that is unfinished,
    /// whatever the media server records of a password moving.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) unfinished: bool,
}

/// An account with no password on it, with when this program offered it where it did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offered {
    /// The account it is about.
    pub member: Member,
    /// When this program offered it, absent where it did not, or where a password has moved
    /// on the account since.
    pub at: Option<Instant>,
}

/// The accounts of a household anybody could sign in to with no password, each with the
/// offer it stands under where it stands under one.
///
/// An account that is switched off is not among them, because nobody can sign in to it, nor
/// the administrator, which is never offered to anybody.
#[must_use]
pub(crate) fn offered(
    household: Vec<Member>,
    invited: &[Invited],
    offers: &Offers,
) -> Vec<Offered> {
    household
        .into_iter()
        .filter(|member| !member.claimed && !member.access.disabled && !member.access.administrator)
        .map(|member| {
            let at = offers
                .get(&member.id)
                .map(|offer| offer.offered)
                .filter(|at| !moved_since(invited, &member.id, *at));
            Offered { member, at }
        })
        .collect()
}

/// Whether the media server records a password moving on account `id` after it was offered
/// at `at`.
fn moved_since(invited: &[Invited], id: &str, at: Instant) -> bool {
    let settled = at.later(SECONDS_TO_SETTLE);
    invited
        .iter()
        .filter(|record| record.member == id)
        .filter_map(|record| record.at)
        .any(|moved| moved > settled)
}

/// The invitations that have run out, and what becomes of each.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Spent {
    /// Offers nobody ever took up, which are removed.
    pub(crate) withdrawn: Vec<Offered>,
    /// Accounts somebody has been in, which are switched off and kept.
    pub(crate) suspended: Vec<Offered>,
}

impl Spent {
    /// Every one of them, whichever becomes of it.
    pub(crate) fn every(&self) -> impl Iterator<Item = &Offered> {
        self.withdrawn.iter().chain(&self.suspended)
    }
}

/// The invitations that have run out: the ones this program offered before `cutoff`.
#[must_use]
pub(crate) fn run_out(offered: &[Offered], cutoff: Instant) -> Spent {
    let mut spent = Spent::default();
    for invitation in offered {
        if invitation.at.is_none_or(|at| at >= cutoff) {
            continue;
        }
        if invitation.member.last_seen.is_some() {
            spent.suspended.push(invitation.clone());
        } else {
            spent.withdrawn.push(invitation.clone());
        }
    }
    spent
}

/// A household as the media server answered it, beside what this program had on record just
/// before it asked.
pub(crate) struct Seen<'a> {
    /// Every account it answered.
    pub(crate) household: &'a [Member],
    /// The record as it stood before.
    pub(crate) offers: &'a Offers,
}

/// Take every offer that is no longer out off the record, as it stands at `now`.
///
/// An offer is no longer out where its account is gone, or was claimed before the offer ran
/// out. **One claimed after its offer ran out is kept**, because nothing here can tell that
/// from one claimed in time that nobody saw, and dropping it would admit whoever claimed a
/// lapsed invitation.
///
/// **In doubt an offer stays**, because one lost is an account left open that nothing takes
/// back. So one recorded or changed since `seen` was read stays, and so does one recorded a
/// moment before, whose account may not be as it was offered yet.
pub(crate) fn closed(offers: &mut Offers, seen: &Seen<'_>, now: Instant) {
    offers.retain(|id, offer| {
        let as_seen = seen.offers.get(id) == Some(offer);
        let settling = now < offer.offered.later(SECONDS_TO_SETTLE);
        let still_out = |held: &Member| &held.id == id && (!held.claimed || lapsed(offer, now));
        !as_seen || settling || seen.household.iter().any(still_out)
    });
}

/// Whether this account's offer ran out while it was still out.
///
/// That is an invitation nobody was seen to claim in time, so whoever holds the account
/// now is not one the household can vouch for. Nothing where the record holds no offer for
/// it, which is every member who was not invited by this program or whose offer was seen
/// taken up.
#[must_use]
pub(crate) fn lapsed_unseen(offers: &Offers, id: &str, now: Instant) -> bool {
    offers.get(id).is_some_and(|offer| lapsed(offer, now))
}

/// Whether an offer has run out at `now`.
fn lapsed(offer: &Offer, now: Instant) -> bool {
    offer.lapses <= now
}

#[cfg(test)]
mod tests;
