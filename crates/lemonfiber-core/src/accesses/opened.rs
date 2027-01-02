//! Whether somebody took up an offer on an account 0.19.2 left without a password.
//!
//! Whoever knew its name could take such an account, before its offer ran out and after. So one
//! that has a password is its person's where they chose it in time, or where the offer has not
//! run out yet; **one seen with a password only after that is nobody's this program can vouch
//! for**, whether they chose it in time or not.

use super::{Access, Chosen, TakenUp, Way};
use crate::instant::Instant;
use crate::invitation::Offer;
use crate::ports::service::{Member, PasswordsChanged};

/// Whether somebody took up `offer`, an [open](crate::invitation::Stage::Open) one on `member`,
/// as it stands at `now`.
///
/// The account had no password when it was offered. So where the media server says whether it has
/// one, that tells whether anybody took it, and otherwise the record of changes does. A change
/// that may be the offer's own says nothing.
pub(super) fn taken_up(
    member: &Member,
    offer: &Offer,
    recorded: Option<&Access>,
    changed: Option<&PasswordsChanged>,
    now: Instant,
) -> TakenUp {
    let moved: Vec<Option<Instant>> = changed
        .into_iter()
        .flat_map(|record| &record.changed)
        .filter(|one| one.member == member.id)
        .map(|one| one.at)
        .collect();
    let theirs = || {
        let dated = moved.iter().flatten().copied();
        dated.filter(|at| *at > offer.offered && !offer.emptied_by(*at))
    };
    let before = recorded
        .and_then(|access| access.chosen)
        .filter(|chosen| chosen.finished && chosen.at >= offer.offered);
    let chosen = before.into_iter().chain(theirs().map(|at| Chosen {
        at,
        by: Way::MediaServer,
        finished: true,
    }));
    if let Some(chosen) = chosen
        .filter(|chosen| chosen.at < offer.lapses)
        .max_by_key(|chosen| chosen.at)
    {
        return TakenUp::Yes(chosen);
    }
    if member.tells_password && !member.claimed {
        return TakenUp::No;
    }
    if member.tells_password && now < offer.lapses {
        return TakenUp::Undated;
    }
    if member.tells_password || theirs().next().is_some() {
        return TakenUp::Late;
    }
    if moved.is_empty() && changed.is_some_and(|record| record.reaches_back) {
        TakenUp::No
    } else {
        TakenUp::NotKnown
    }
}

#[cfg(test)]
mod tests;
