//! What an invitation is, and when it has run out.
//!
//! An invitation is an account made by the operator that nobody has chosen a password for yet:
//! claimed by whoever chooses one, and taken back if nobody does. The account itself is
//! the media server's; **that it was offered, and when**, is written down here.
//!
//! **Only an account this program wrote down offering is an invitation.** The household is
//! the media server's, and an account that opens without a password may be one somebody made there
//! by hand, or a member's who took their password off. Those are theirs: they are never
//! dated here, never run out and are never taken back, and the operator is told about them.
//! A record that cannot be read names nobody, and so takes nothing back.
//!
//! **Whether somebody took an offer up is judged, never read off the account.** An invited
//! account holds a password nobody was told, so having one says nothing. What says it is the
//! record of claims and what the media server remembers of passwords changed since.
//!
//! **What running out costs depends on whose account it is.** An offer nobody ever took
//! up is an account with nothing on it, and it is removed. An account somebody has been
//! in — reset, and not claimed again in time — holds what they watched, and removing it
//! would take that with it; so it is switched off instead, and kept for a reissue to
//! switch back on.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::accesses::judging::{Judged, Stand};
use crate::instant::Instant;
use crate::ports::service::Member;

/// How long an invitation stands before it is withdrawn.
pub(crate) const HOURS_TO_CLAIM: i64 = 48;

/// [`HOURS_TO_CLAIM`] in seconds.
pub(crate) const SECONDS_TO_CLAIM: u64 = HOURS_TO_CLAIM.unsigned_abs() * 60 * 60;

/// How long after an offer is written down its account may still be changing, in seconds: a
/// reset is written down first and takes the password off after.
const SECONDS_TO_SETTLE: u64 = 5 * 60;

/// How long after an invitation is over the decline service may take to put back how many wrong
/// passwords its account allows, in seconds.
pub(crate) const SECONDS_TO_PUT_BACK: u64 = 2 * 60;

pub(crate) use crate::config::paths::INVITATIONS as RECORD;

/// The shape of [`Offers`] this build reads and writes. A record in another shape is refused
/// rather than read as far as it happens to agree.
const FORMAT: u32 = 2;

/// What this program offered, by the account it offered it on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Filed")]
pub(crate) struct Offers {
    /// The shape the record is written in; [`FORMAT`] for this build.
    format: u32,
    /// Every offer, by the media server's id for its account.
    #[serde(rename = "offers")]
    out: BTreeMap<String, Offer>,
    /// The accounts being made, by the name asked for in lower case, each with when that
    /// began: one still here was cut off, and whether the media server made it is not known.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) making: BTreeMap<String, Instant>,
}

/// [`Offers`] as a file holds them, before their shape is known to be this build's.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Filed {
    format: u32,
    offers: BTreeMap<String, Offer>,
    #[serde(default)]
    making: BTreeMap<String, Instant>,
}

impl TryFrom<Filed> for Offers {
    type Error = String;

    fn try_from(filed: Filed) -> Result<Self, String> {
        let Filed {
            format,
            offers,
            making,
        } = filed;
        if format != FORMAT {
            return Err(format!(
                "it is written in format {format}, and this build reads format {FORMAT}"
            ));
        }
        Ok(Self {
            format,
            out: offers,
            making,
        })
    }
}

impl Default for Offers {
    fn default() -> Self {
        Self::from_iter([])
    }
}

impl FromIterator<(String, Offer)> for Offers {
    fn from_iter<I: IntoIterator<Item = (String, Offer)>>(offers: I) -> Self {
        Self {
            format: FORMAT,
            out: offers.into_iter().collect(),
            making: BTreeMap::new(),
        }
    }
}

impl std::ops::Deref for Offers {
    type Target = BTreeMap<String, Offer>;

    fn deref(&self) -> &Self::Target {
        &self.out
    }
}

impl std::ops::DerefMut for Offers {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.out
    }
}

impl Offers {
    /// These, with each account of `household` that was being made when a run was cut off as
    /// an offer that is unfinished: the media server made it, and nobody was handed anything
    /// that opens it. One it holds no account for by that name is left, because the media
    /// server may be about to make it.
    #[must_use]
    pub(crate) fn found_made(mut self, household: &[Member]) -> Self {
        let named = |member: &Member| member.name.to_lowercase();
        for member in household {
            let Some(began) = self.making.remove(&named(member)) else {
                continue;
            };
            self.out
                .entry(member.id.clone())
                .or_insert_with(|| Offer::begun(began));
        }
        self
    }
}

/// Every offer on record, none where there is no record.
///
/// # Errors
///
/// Where the record is there and cannot be read: what it holds is then not known, and nobody
/// is taken back or called open on it.
pub(crate) fn on_record(ctx: &crate::app::Ctx) -> Result<Offers, Box<crate::error::Problem>> {
    crate::app::record::read(crate::app::targets::beside_env(ctx, RECORD).as_deref())
}

/// Every offer on record beside `household`, with each account that was being made when a run
/// was cut off written down as an offer that is unfinished. A rehearsal writes nothing.
///
/// # Errors
///
/// Where the record cannot be read, or what was found cannot be written down.
pub(crate) fn on_record_beside(
    ctx: &crate::app::Ctx,
    household: &[Member],
) -> Result<Offers, Box<crate::error::Problem>> {
    let offers = on_record(ctx)?;
    if offers.making.is_empty() {
        return Ok(offers);
    }
    let found = offers.clone().found_made(household);
    if found != offers && !ctx.dry_run {
        crate::app::record::changed(ctx, RECORD, &mut |held: &mut Offers| {
            *held = std::mem::take(held).found_made(household);
        })?;
    }
    Ok(found)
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
    /// The hash of the secret its links carry. The secret went out on the invitation and is
    /// kept nowhere, so a copy of this record opens nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) claim: Option<lemonfiber_sidecar::TokenHash>,
    /// The password the account holds until somebody chooses one, sealed under that secret.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) sealed: Option<String>,
    /// Whether that password is a one-time code.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) code: bool,
    /// Whether its account may not hold the password it is offered with yet: written down
    /// first and not dated again since. Nobody has taken up an offer that is unfinished,
    /// whatever the media server records of a password moving.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) unfinished: bool,
}

impl Offer {
    /// An offer begun at `at`, whose account may not hold the password it is offered with yet.
    #[must_use]
    pub(crate) fn begun(at: Instant) -> Self {
        Self {
            offered: at,
            lapses: at.later(SECONDS_TO_CLAIM),
            claim: None,
            sealed: None,
            code: false,
            unfinished: true,
        }
    }
}

/// An account nobody has taken up or that anybody can get in to, with when this program offered
/// it where it did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offered {
    /// The account it is about.
    pub member: Member,
    /// When this program offered it, absent where no invitation of its own is out for it.
    pub at: Option<Instant>,
    /// Whether anything says that somebody has ever been in it.
    pub been_in: bool,
}

/// The accounts of `judged` nobody took up, each with the offer it stands under, and those
/// that open to anybody without being an invitation.
///
/// An account that is switched off is not among them, because nobody can sign in to it, nor
/// the administrator, which is never offered to anybody. Neither is one somebody got in to with
/// a one-time code, nor one of which it could not be told whether somebody took it up: both are
/// left as they are.
#[must_use]
pub(crate) fn offered(judged: &Judged, offers: &Offers) -> Vec<Offered> {
    judged
        .accounts
        .iter()
        .filter(|member| !member.access.disabled && !member.access.administrator)
        .filter_map(|member| {
            let at = match judged.stands.get(&member.id)? {
                Stand::Out => offers.get(&member.id).map(|offer| offer.offered),
                Stand::Open => None,
                Stand::Code | Stand::Unsure | Stand::Pending | Stand::Theirs(_) => return None,
            };
            let kept = judged.held.of(&member.id);
            let recorded =
                kept.is_some_and(|kept| kept.chosen.is_some() || kept.code_used.is_some());
            Some(Offered {
                member: member.clone(),
                at,
                been_in: recorded || member.last_seen.is_some() || member.last_signed_in.is_some(),
            })
        })
        .collect()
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
        if invitation.been_in {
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
