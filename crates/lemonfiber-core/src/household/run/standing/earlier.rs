//! What the operator is told of the people 0.19.2 invited, whose accounts have no password.

use std::collections::BTreeMap;

use crate::accesses::judging::{Judged, Stand};
use crate::instant::Instant;
use crate::invitation::{Offer, Offers, Seen, once_it_runs_out};
use crate::ports::service::Member;

/// What the decline service does by itself with an offer left open.
pub(super) type Ends<'a> = &'a dyn Fn(&Offer) -> bool;

/// What is said of the offers of 0.19.2 among `offers` at `now`, save of one that is `over`: each
/// that leaves an account of `judged` open to anybody, and how many are on none any more, those
/// `removed` at the end of their window left out. Nothing where a service outside the stack holds
/// the accounts: whether somebody can sign in is not the offer's doing there.
pub(super) fn told(
    judged: &Judged,
    offers: &Offers,
    (over, ends): (&dyn Fn(&String) -> bool, Ends<'_>),
    (removed, now): (&BTreeMap<String, String>, Instant),
) -> Vec<String> {
    if judged.outside.is_some() {
        return Vec::new();
    }
    let seen = Seen {
        household: &judged.accounts,
        offers,
    };
    let mut told = left_open(judged, offers, (over, ends));
    told.extend(late(judged));
    told.extend(astray(&seen, removed, now));
    told
}

/// Each account of `judged` such an offer of `offers` leaves open to anybody, save one whose
/// offer is `over`.
fn left_open(
    judged: &Judged,
    offers: &Offers,
    (over, ends): (&dyn Fn(&String) -> bool, Ends<'_>),
) -> Vec<String> {
    standing_as(judged, Stand::Out)
        .filter(|account| !account.access.disabled && !over(&account.id))
        .filter_map(|account| Some((account, offers.get(&account.id)?)))
        .filter(|(_, offer)| offer.is_open())
        .map(|(account, offer)| still_open(account, ends(offer)))
        .collect()
}

/// Each account of `judged` that stands as `stand`.
fn standing_as(judged: &Judged, stand: Stand) -> impl Iterator<Item = &Member> {
    let stands = move |id: &String| judged.stands.get(id) == Some(&stand);
    judged
        .accounts
        .iter()
        .filter(move |account| stands(&account.id))
}

/// Each account of `judged` first seen with a password once its offer had run out.
fn late(judged: &Judged) -> impl Iterator<Item = String> {
    standing_as(judged, Stand::Late).map(|account| {
        let name = &account.name;
        let command = crate::commands::reissue(name);
        format!(
            "{name}'s account has a password, and was first seen with one after the invitation to \
             it had run out, so whether {name} chose it is not known. lemonfiber does not let \
             {name} in, and leaves the account as it is at the media server. Run {command} to get \
             {name} a new link"
        )
    })
}

/// What is said of `account`.
fn still_open(account: &Member, ends: bool) -> String {
    let name = &account.name;
    let command = crate::commands::reissue(name);
    format!(
        "{name} was invited by an earlier version of lemonfiber, so the account has no password \
         and anybody who knows the name can sign in as {name}. The link {name} was sent for the \
         app opens nothing any more, and signing in at the media server with the name alone still \
         works. Run {command} to close the account and get {name} a new link. Otherwise {}",
        once_it_runs_out(ends)
    )
}

/// How many such offers, good still at `now`, the media server holds no account for, save those
/// whose account was `removed` at the end of its window. Nothing where there are none.
fn astray(seen: &Seen<'_>, removed: &BTreeMap<String, String>, now: Instant) -> Option<String> {
    let gone = seen
        .offers
        .keys()
        .filter(|id| !removed.contains_key(*id) && seen.astray(id, now))
        .count();
    (gone > 0).then(|| {
        format!(
            "of the people an earlier version of lemonfiber invited, {gone} had an account the \
             media server holds no more, so nothing they were sent lets them in. Their names are \
             not on record: invite again whoever is missing here, unless you removed them"
        )
    })
}

#[cfg(test)]
mod tests;
