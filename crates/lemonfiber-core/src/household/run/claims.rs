//! How each account is got in to, from what the decline service says somebody chose and what
//! is on record.

use std::collections::BTreeMap;

use super::standing::{self, Invitations};
use crate::accesses::judging::{Judged, Stand, counting, judged};
use crate::accesses::{Access, Answered, Chosen, OnRecord, Tried, Way};
use crate::app::Ctx;
use crate::error::Problem;
use crate::instant::Instant;
use crate::invitation::{Offer, Offers, Stage};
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
    let stand = judged.stands.get(&account.id).copied();
    let out = offer.filter(|_| !matches!(stand, Some(Stand::Theirs(_))));
    let invited_at = out.map(|offer| offer.offered);
    let taken_out = Some(account.taken_out);
    if let Some(host) = &judged.outside {
        return MemberEntry {
            own_account: Some(host.clone()),
            accepted: Some(matches!(stand, Some(Stand::Theirs(_)))),
            invited_at,
            taken_out,
            ..MemberEntry::default()
        };
    }
    let nothing = Access::default();
    let access = judged.held.of(&account.id).unwrap_or(&nothing);
    let passwordless = judged.passwordless.contains(&account.id);
    let told = match stand.unwrap_or(Stand::Unsure) {
        Stand::Out if offer.is_some_and(Offer::is_open) => invited_open(),
        _ if passwordless => open(None),
        Stand::Open => open(counting(access)),
        Stand::Out => invited(account, offer, now),
        Stand::Code => coded(account, offer, now),
        Stand::Theirs(Some(chosen)) if chosen.finished => chose(chosen),
        Stand::Unsure if offer.is_none() => nobodys_yet(account),
        Stand::Unsure => untold(),
        Stand::Late => late(account),
        Stand::Pending | Stand::Theirs(Some(_)) => not_known(None),
        Stand::Theirs(None) => unrecorded(account, access, now),
    };
    MemberEntry {
        way_in: Some(told.way),
        way_said: Some(told.said),
        chosen: told.chosen.map(|chosen| PasswordChosen {
            at: chosen.at,
            by: match chosen.by {
                Way::Page => ChosenAt::Page,
                Way::App => ChosenAt::App,
                Way::MediaServer => ChosenAt::MediaServer,
            },
        }),
        code_used: access.code_used,
        invited_at,
        link_until: out
            .filter(|offer| offer.stage.is_ready())
            .map(|offer| offer.lapses),
        tried_at: told.tried_at,
        locked: None,
        own_account: None,
        accepted: None,
        taken_out,
    }
}

/// How somebody gets in, with the moments what is said of it rests on beside it and none in it.
struct Told {
    /// The way.
    way: WayIn,
    /// The same in words.
    said: String,
    /// When and how the password was chosen.
    chosen: Option<Chosen>,
    /// When the doctor tried the account, where what is said rests on that.
    tried_at: Option<Instant>,
}

impl Told {
    /// `way` as `said`, resting on no moment.
    const fn plain(way: WayIn, said: String) -> Self {
        Self {
            way,
            said,
            chosen: None,
            tried_at: None,
        }
    }
}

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
        return coded(account, None, now);
    }
    if since.is_some() || access.chosen.is_some() {
        return not_known(counting(access));
    }
    let asked = counting(access);
    let asks = asked
        .as_ref()
        .filter(|tried| tried.answered == Answered::Asks)
        .map(|tried| tried.at);
    if account.tells_password || asks.is_some() {
        let said = "gets in with a password of their own".to_owned();
        Told {
            tried_at: asks.filter(|_| !account.tells_password),
            ..Told::plain(WayIn::Password, said)
        }
    } else {
        not_known(asked)
    }
}

fn chose(chosen: Chosen) -> Told {
    let at = match chosen.by {
        Way::Page => "on the page of their personal link",
        Way::App => "in the app",
        Way::MediaServer => "at the media server",
    };
    let said = format!("gets in with a password of their own, chosen {at}");
    Told {
        chosen: Some(chosen),
        ..Told::plain(WayIn::Password, said)
    }
}

fn open(tried: Option<Tried>) -> Told {
    let found = tried.as_ref().map_or("", |_| ", as the doctor found");
    let said = format!("has no password: anybody who knows the name gets in{found}");
    Told {
        tried_at: tried.map(|tried| tried.at),
        ..Told::plain(WayIn::Open, said)
    }
}

fn invited(account: &Member, offer: Option<&Offer>, now: Instant) -> Told {
    let link = match offer {
        None => String::new(),
        Some(offer) if offer.stage == Stage::Unfinished => format!(
            "; no link was handed out, because making it was cut off, and {} gives one",
            crate::commands::reissue(&account.name)
        ),
        Some(offer) if offer.lapses > now => "; the link is good still".to_owned(),
        Some(_) => "; the link ran out".to_owned(),
    };
    let said = format!("invited, and nobody has got in yet{link}");
    Told::plain(WayIn::Invited, said)
}

/// What is said of an account 0.19.2 offered, which nobody chose a password on.
fn invited_open() -> Told {
    let said = "invited by an earlier version of lemonfiber, so the account has no password: \
                anybody who knows the name gets in"
        .to_owned();
    Told::plain(WayIn::Open, said)
}

fn coded(account: &Member, offer: Option<&Offer>, now: Instant) -> Told {
    let link = if offer.is_some_and(|offer| offer.lapses > now) {
        "the link to choose one is good still".to_owned()
    } else {
        format!(
            "the link to choose one has run out, and {} gives a new one",
            crate::commands::reissue(&account.name)
        )
    };
    let said =
        format!("signed in with the one-time code and has no password of their own yet; {link}");
    Told::plain(WayIn::Code, said)
}

/// What is said of an account whose person was invited, where whether they chose a password is
/// not known. The account holds one either way.
fn untold() -> Told {
    let said = "whether somebody chose a password with their invitation is not known".to_owned();
    Told::plain(WayIn::NotKnown, said)
}

/// What is said of an account that was first seen with a password once its invitation had run out.
fn late(account: &Member) -> Told {
    let said = format!(
        "has a password, and whether the person invited chose it is not known: the invitation had \
         run out when that was first seen, so lemonfiber does not let them in; {} gives its person \
         a new way in",
        crate::commands::reissue(&account.name)
    );
    Told::plain(WayIn::NotKnown, said)
}

/// What is said of an account by the name of one that was being made when a run was cut off.
fn nobodys_yet(account: &Member) -> Told {
    let said = format!(
        "an invitation by this name was cut off while its account was being made, so whether this \
         is that account, whose password nobody was told, or somebody's own is not known; \
         lemonfiber leaves it as it is, and {} gives its person a way in",
        crate::commands::reissue(&account.name)
    );
    Told::plain(WayIn::NotKnown, said)
}

fn not_known(tried: Option<Tried>) -> Told {
    let tried_at = tried.as_ref().map(|tried| tried.at);
    let asked = tried.map_or_else(String::new, |tried| {
        let why = tried
            .because
            .map_or_else(String::new, |why| format!(", since {why}"));
        format!("; the doctor could not tell{why}")
    });
    let said = format!("whether the account has a password is not known{asked}");
    Told {
        tried_at,
        ..Told::plain(WayIn::NotKnown, said)
    }
}

/// How an account is got in to where nothing on record can be read.
fn unread() -> MemberEntry {
    let told = not_known(None);
    MemberEntry {
        way_in: Some(told.way),
        way_said: Some(told.said),
        ..MemberEntry::default()
    }
}

#[cfg(test)]
mod tests;
