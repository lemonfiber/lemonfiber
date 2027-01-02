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
//! **What running out costs depends on whose account it is.** An account this program made for
//! an invitation nobody ever took up has nothing on it, and it is removed. An account somebody has
//! been in holds what they watched, and one that was there before its offer is somebody else's to
//! remove; so either is switched off instead, and kept for a reissue to switch back on. An offer
//! that does not say who made its account is one of an account that was there.
//!
//! A share with an account held outside the stack goes with its offer, whoever made it: that
//! account stays where it is held.

mod earlier;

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
/// reset is written down first and replaces the password after.
const SECONDS_TO_SETTLE: u64 = 5 * 60;

pub(crate) use crate::config::paths::INVITATIONS as RECORD;

/// The shape of [`Offers`] this build writes. A record that names another is refused rather than
/// read as far as it happens to agree, and one that names none is [one of 0.19.2](earlier).
const FORMAT: u32 = 2;

/// What this program offered, by the account it offered it on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "serde_json::Value")]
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

/// [`Offers`] as a file that names its shape holds them, before that is known to be this build's.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Filed {
    format: u32,
    offers: BTreeMap<String, Offer>,
    #[serde(default)]
    making: BTreeMap<String, Instant>,
}

impl TryFrom<serde_json::Value> for Offers {
    type Error = String;

    fn try_from(filed: serde_json::Value) -> Result<Self, String> {
        let unread = |why: serde_json::Error| why.to_string();
        if filed.is_object() && filed.get("format").is_none() {
            return earlier::offers(filed).map(Self::from_iter).map_err(unread);
        }
        let Filed {
            format,
            offers,
            making,
        } = serde_json::from_value(filed).map_err(unread)?;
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
    /// Whether `account` has the name of one that was being made when a run was cut off, and
    /// nothing says whose it is: no offer is on record of it, and nobody has been in it.
    ///
    /// The name is all there is to go by, and somebody may have made an account under it at the
    /// media server since. So it is no offer of this program's: it is said to the operator, it
    /// never runs out, and nothing is taken back or refused for it.
    #[must_use]
    pub(crate) fn cut_off(&self, account: &Member) -> bool {
        self.making.contains_key(&account.name.to_lowercase())
            && !self.out.contains_key(&account.id)
            && account.last_seen.is_none()
            && account.last_signed_in.is_none()
    }

    /// Whether offering an account to the one there as `already`, or to a new one, has the service
    /// that answers invitations hold any it may not remove.
    #[must_use]
    pub(crate) fn keeps(&self, already: Option<&Member>) -> bool {
        let made = |id: &String| self.out.get(id).is_some_and(|offer| offer.made);
        already.is_some_and(|member| !made(&member.id))
            || self
                .out
                .values()
                .any(|offer| offer.sealed.is_some() && !offer.made)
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

/// What the account of an offer opens by.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Stage {
    /// The password it is offered with.
    #[default]
    Ready,
    /// That password may not be on it yet: the offer was written down first and not dated again
    /// since. Nobody has taken up an offer that is unfinished, whatever the media server records
    /// of a password moving.
    Unfinished,
    /// Its name alone: 0.19.2 offered it without a password. Whoever knows the name gets in until
    /// it runs out, and no link of it opens anything.
    Open,
}

impl Stage {
    /// Whether the account holds the password it is offered with.
    #[must_use]
    pub(crate) const fn is_ready(&self) -> bool {
        matches!(self, Self::Ready)
    }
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
    /// The SHA-256 of the secret its links carry, in lowercase hexadecimal. The secret went
    /// out on the invitation and is kept nowhere, so a copy of this record opens nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) claim: Option<String>,
    /// The password the account holds until somebody chooses one, sealed under that secret.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) sealed: Option<String>,
    /// Whether that password is a one-time code.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) code: bool,
    /// What its account opens by.
    #[serde(default, skip_serializing_if = "Stage::is_ready")]
    pub(crate) stage: Stage,
    /// Whether this program made its account, for this invitation or for an earlier one still on
    /// record. Where a record does not say, it did not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) made: bool,
}

impl Offer {
    /// An offer begun at `at`, whose account may not hold the password it is offered with yet,
    /// and was there already.
    #[must_use]
    pub(crate) fn begun(at: Instant) -> Self {
        Self {
            offered: at,
            lapses: at.later(SECONDS_TO_CLAIM),
            claim: None,
            sealed: None,
            code: false,
            stage: Stage::Unfinished,
            made: false,
        }
    }

    /// Whether whoever knows the name of its account gets in.
    #[must_use]
    pub(crate) const fn is_open(&self) -> bool {
        matches!(self.stage, Stage::Open)
    }

    /// Whether a password changed at `at` may be this program's own doing: 0.19.2 took the
    /// password off an account it reset a moment after it wrote the offer down.
    #[must_use]
    pub(crate) fn emptied_by(&self, at: Instant) -> bool {
        self.is_open() && at <= self.emptied()
    }

    /// The last moment 0.19.2 may have taken the password off its account.
    #[must_use]
    pub(crate) fn emptied(&self) -> Instant {
        self.offered.later(SECONDS_TO_SETTLE)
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
    /// Whether it is switched off and kept, rather than removed, where the offer runs out:
    /// somebody has been in it, or it was there before.
    pub kept: bool,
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
            let offer = offers.get(&member.id);
            let at = match judged.stands.get(&member.id)? {
                Stand::Out => offer.map(|offer| offer.offered),
                Stand::Open => None,
                Stand::Code | Stand::Unsure | Stand::Late | Stand::Pending | Stand::Theirs(_) => {
                    return None;
                }
            };
            let access = judged.held.of(&member.id);
            let used = access.is_some_and(|one| one.chosen.is_some() || one.code_used.is_some());
            let been_in = used || member.last_seen.is_some() || member.last_signed_in.is_some();
            let ours = judged.outside.is_some() || offer.is_some_and(|offer| offer.made);
            Some(Offered {
                member: member.clone(),
                at,
                kept: been_in || !ours,
            })
        })
        .collect()
}

/// The invitations that have run out, and what becomes of each.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Spent {
    /// Offers nobody ever took up on accounts this program made, which are removed.
    pub(crate) withdrawn: Vec<Offered>,
    /// Accounts somebody has been in or that were there before, which are switched off and kept.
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
        if invitation.kept {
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

impl Seen<'_> {
    /// Whether the offer on account `id` is an [open](Stage::Open) one that has not run out at
    /// `now` and whose account the media server does not hold.
    #[must_use]
    pub(crate) fn astray(&self, id: &str, now: Instant) -> bool {
        self.offers
            .get(id)
            .is_some_and(|offer| offer.is_open() && !lapsed(offer, now))
            && !self.household.iter().any(|held| held.id == id)
    }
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
/// moment before, whose account may not be as it was offered yet. An [open](Stage::Open) one
/// whose account is gone stays until it runs out: nobody took that account back, so the
/// operator is told that its person has no way in.
///
/// The note that an account was being made goes too, once the media server had the time to make
/// it and holds none under that name, or one somebody has been in.
pub(crate) fn closed(offers: &mut Offers, seen: &Seen<'_>, now: Instant) {
    offers.retain(|id, offer| {
        let as_seen = seen.offers.get(id) == Some(offer);
        let settling = now < offer.offered.later(SECONDS_TO_SETTLE);
        let still_out = |held: &Member| &held.id == id && (!held.claimed || lapsed(offer, now));
        !as_seen || settling || seen.household.iter().any(still_out) || seen.astray(id, now)
    });
    let unknown: Vec<String> = seen
        .household
        .iter()
        .filter(|account| offers.cut_off(account))
        .map(|account| account.name.to_lowercase())
        .collect();
    offers
        .making
        .retain(|name, began| now < began.later(SECONDS_TO_SETTLE) || unknown.contains(name));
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

/// What becomes of the account of an [open](Stage::Open) offer once it runs out, where the
/// service that answers invitations `ends` it by itself or does not.
pub(crate) const fn once_it_runs_out(ends: bool) -> &'static str {
    if ends {
        "the account is switched off once the invitation runs out"
    } else {
        "nothing is sure to close the account once the invitation runs out: it stays open until \
         lemonfiber next reads the household, or until that command is run"
    }
}

#[cfg(test)]
mod tests;
