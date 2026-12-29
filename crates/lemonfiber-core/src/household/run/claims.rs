//! How each account is got in to, from what the decline service says somebody chose and what
//! is on record.

use std::collections::BTreeMap;

use super::standing::{self, Invitations};
use crate::accesses::judging::{counting, judged, Judged, Stand};
use crate::accesses::{Access, Answered, Chosen, OnRecord, Tried, Way};
use crate::app::Ctx;
use crate::error::Problem;
use crate::instant::Instant;
use crate::invitation::{Offer, Offers};
use crate::model::{ChosenAt, MemberEntry, PasswordChosen, WayIn};
use crate::ports::service::{Household, Member};

/// A household judged: its accounts, where its invitations stand and how each account is got
/// in to, by the account's id.
pub(super) struct Gathered {
    /// Every account, as it is judged.
    pub(super) accounts: Vec<Member>,
    /// Where the invitations among them stand.
    pub(super) invitations: Invitations,
    /// How each is got in to.
    pub(super) entries: BTreeMap<String, MemberEntry>,
}

/// `accounts` judged on `offers`, with what could not be told added to `noted`.
///
/// Where the record of offers or of accesses cannot be read, how anybody gets in is not known,
/// and nothing is taken back or taken off a record.
pub(super) async fn gathered(
    ctx: &Ctx,
    server: &dyn Household,
    (accounts, offers): (Vec<Member>, Result<Offers, Box<Problem>>),
    noted: &mut Vec<String>,
) -> Gathered {
    let (offers, problem) = match offers {
        Ok(offers) => (offers, None),
        Err(problem) => (Offers::default(), Some(problem)),
    };
    let judged = judged(ctx, server, accounts, &offers).await;
    if !judged.heard {
        noted.push(
            "the service people choose their password at did not say who did, or it could not be \
             written down, so what is shown of it is what was known before"
                .to_owned(),
        );
    }
    let why = match (&judged.held, problem) {
        (OnRecord::Unreadable(problem), _) => Some(problem.summary.clone()),
        (_, problem) => problem.map(|problem| problem.summary),
    };
    let invitations = if let Some(why) = &why {
        noted.push(format!(
            "how anybody here gets in is not known, and no invitation is taken back: {why}"
        ));
        Invitations::default()
    } else {
        standing::invitations(ctx, server, &judged, &offers, noted).await
    };
    let entries = judged
        .accounts
        .iter()
        .map(|account| {
            let entry = if why.is_some() {
                unread()
            } else {
                entry(account, &judged, offers.get(&account.id), ctx.stamp())
            };
            (account.id.clone(), entry)
        })
        .collect();
    Gathered {
        accounts: judged.accounts,
        invitations,
        entries,
    }
}

/// How `account` is got in to, at `now`.
pub(crate) fn entry(
    account: &Member,
    judged: &Judged,
    offer: Option<&Offer>,
    now: Instant,
) -> MemberEntry {
    let nothing = Access::default();
    let access = judged.held.of(&account.id).unwrap_or(&nothing);
    let stand = judged.stands.get(&account.id).copied();
    let passwordless = judged.passwordless.contains(&account.id);
    let (way, said, chosen) = match stand.unwrap_or(Stand::Unsure) {
        _ if passwordless => (WayIn::Open, open(None), None),
        Stand::Open => (WayIn::Open, open(counting(access)), None),
        Stand::Out => (WayIn::Invited, invited(offer, now), None),
        Stand::Code => (WayIn::Code, coded(account, access, offer, now), None),
        Stand::Unsure => not_known(None),
        Stand::Theirs(Some(chosen)) if chosen.finished => {
            (WayIn::Password, chose(chosen), Some(chosen))
        }
        Stand::Theirs(Some(_)) => not_known(None),
        Stand::Theirs(None) => unrecorded(account, access, now),
    };
    let out = offer.filter(|_| !matches!(stand, Some(Stand::Theirs(_))));
    MemberEntry {
        way_in: Some(way),
        way_said: Some(said),
        chosen: chosen.map(|chosen| PasswordChosen {
            at: chosen.at,
            by: match chosen.by {
                Way::Page => ChosenAt::Page,
                Way::App => ChosenAt::App,
                Way::MediaServer => ChosenAt::MediaServer,
            },
        }),
        code_used: access.code_used,
        invited_at: out.map(|offer| offer.offered),
        link_until: out.map(|offer| offer.lapses),
        locked: None,
    }
}

/// A way in, what is said of it, and when and how the password was chosen.
type Told = (WayIn, String, Option<Chosen>);

/// What is said of an account that is somebody's own, with no word on record of when they chose
/// its password.
fn unrecorded(account: &Member, access: &Access, now: Instant) -> Told {
    let since = access.reset;
    let coded_since = access
        .code_used
        .is_some_and(|used| since.is_none_or(|since| used >= since));
    if coded_since
        && access
            .chosen
            .is_none_or(|chosen| Some(chosen.at) < access.code_used)
    {
        return (WayIn::Code, coded(account, access, None, now), None);
    }
    if since.is_some() || access.chosen.is_some() {
        return not_known(counting(access));
    }
    let asked = counting(access);
    let asks = asked
        .as_ref()
        .is_some_and(|tried| tried.answered == Answered::Asks);
    if account.tells_password || asks {
        let said = "gets in with a password of their own".to_owned();
        (WayIn::Password, said, None)
    } else {
        not_known(asked)
    }
}

fn chose(chosen: Chosen) -> String {
    let at = match chosen.by {
        Way::Page => "on the page of their personal link",
        Way::App => "in the app",
        Way::MediaServer => "at the media server",
    };
    format!(
        "gets in with a password of their own, chosen {at} on {}",
        chosen.at.said()
    )
}

fn open(tried: Option<Tried>) -> String {
    let found = tried.map_or_else(String::new, |tried| {
        format!(", as the doctor found on {}", tried.at.said())
    });
    format!("has no password: anybody who knows the name gets in{found}")
}

fn invited(offer: Option<&Offer>, now: Instant) -> String {
    let Some(offer) = offer else {
        return "invited, and nobody has got in yet".to_owned();
    };
    let link = if offer.lapses > now {
        format!("the link is good until {}", offer.lapses.said())
    } else {
        format!("the link ran out on {}", offer.lapses.said())
    };
    format!(
        "invited on {}, and nobody has got in yet; {link}",
        offer.offered.said()
    )
}

fn coded(account: &Member, access: &Access, offer: Option<&Offer>, now: Instant) -> String {
    let used = access
        .code_used
        .map_or_else(String::new, |used| format!(" on {}", used.said()));
    let link = match offer.filter(|offer| offer.lapses > now) {
        Some(offer) => format!(
            "the link to choose one is good until {}",
            offer.lapses.said()
        ),
        None => format!(
            "the link to choose one has run out, and `{}` gives a new one",
            crate::shell::reissue(&account.name)
        ),
    };
    format!("signed in with the one-time code{used} and has no password of their own yet; {link}")
}

fn not_known(tried: Option<Tried>) -> Told {
    let asked = tried.map_or_else(String::new, |tried| {
        let why = tried
            .because
            .map_or_else(String::new, |why| format!(", since {why}"));
        format!("; the doctor could not tell on {}{why}", tried.at.said())
    });
    let said = format!("whether the account has a password is not known{asked}");
    (WayIn::NotKnown, said, None)
}

/// How an account is got in to where nothing on record can be read.
fn unread() -> MemberEntry {
    let (way, said, _) = not_known(None);
    MemberEntry {
        way_in: Some(way),
        way_said: Some(said),
        ..MemberEntry::default()
    }
}

#[cfg(test)]
mod tests;
