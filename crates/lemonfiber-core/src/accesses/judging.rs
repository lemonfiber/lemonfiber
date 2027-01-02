//! How each account of a household stands, judged once from everything that is known of it.
//!
//! The listing, the sweep of what ran out and the doctor all go by this one judgement, so none
//! of them calls an account safe, open or unused that another does not. Whatever could not be
//! told is said as that: it takes nothing back and calls nobody safe.

use std::collections::{BTreeMap, BTreeSet};

use crate::app::{Ctx, record};
use crate::config::paths::ACCESSES as RECORD;
use crate::instant::Instant;
use crate::invitation::{Offers, Stage};
use crate::ports::service::{Claims, Household, Member, PasswordsChanged};

use super::{Access, Accesses, Answered, Chosen, OnRecord, TakenUp, Tried, on_record, taken_up};

/// How one account stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stand {
    /// Offered, and nobody took it up.
    Out,
    /// Offered, and got in to with its one-time code, no password being chosen since.
    Code,
    /// Offered, and whether somebody took it up could not be told; or of the name of an account
    /// that was being made when a run was cut off, and whether it is that one could not be.
    Unsure,
    /// Offered, and seen with a password only once the offer had run out: whose it is cannot be
    /// vouched for.
    Late,
    /// Somebody's own, with when and how they chose its password where that is known.
    Theirs(Option<Chosen>),
    /// No invitation, and open to anybody who knows its name.
    Open,
    /// Shared with at the service outside the stack that holds the accounts, by somebody other
    /// than this program, and not accepted.
    Pending,
}

/// A household as the media server answered it, with how each account stands.
pub(crate) struct Judged {
    /// Every account: called claimed only where it is somebody's own, and last used when
    /// somebody did rather than when the doctor tried it.
    pub(crate) accounts: Vec<Member>,
    /// How each stands, by its id.
    pub(crate) stands: BTreeMap<String, Stand>,
    /// The ones the media server itself says have no password.
    pub(crate) passwordless: BTreeSet<String>,
    /// What is on record of them.
    pub(crate) held: OnRecord,
    /// Whether what the decline service recorded of claims was read and kept, or there is no
    /// such service.
    pub(crate) heard: bool,
    /// The host outside the stack that holds the accounts, where one does.
    pub(crate) outside: Option<String>,
}

/// `accounts` as they were just read, judged on `offers`, on what is on record and on what the
/// decline service and the media server say now.
pub(crate) async fn judged(
    ctx: &Ctx,
    server: &dyn Household,
    accounts: Vec<Member>,
    offers: &Offers,
) -> Judged {
    let (held, heard) = claims_read(ctx).await;
    paid(ctx, &accounts, &held);
    let outside = crate::app::targets::accounts_outside(ctx);
    let changes = if outside.is_some() {
        BTreeMap::new()
    } else {
        changes(server, &accounts, offers).await
    };
    let mut stands = BTreeMap::new();
    let mut judged = Vec::new();
    let mut passwordless = BTreeSet::new();
    for account in accounts {
        let stand = if outside.is_some() {
            shared(&account, offers)
        } else {
            stand(
                &account,
                offers,
                &held,
                changes.get(&account.id),
                ctx.stamp(),
            )
        };
        if account.tells_password && !account.claimed {
            passwordless.insert(account.id.clone());
        }
        let mut account = marked(account, &held);
        account.claimed = matches!(stand, Stand::Theirs(_));
        stands.insert(account.id.clone(), stand);
        judged.push(account);
    }
    Judged {
        accounts: judged,
        stands,
        passwordless,
        held,
        heard,
        outside,
    }
}

/// For how many seconds a reset may be under way: a right it wrote down as owed since is its own
/// to let go of.
const UNDER_WAY: u64 = 600;

/// Let go of the right each of `accounts` is owed by what `held` says and has all the same: the
/// reset that wrote it down was cut off before it took anything. A rehearsal writes nothing, and
/// one that could not be written stays for the next reading.
fn paid(ctx: &Ctx, accounts: &[Member], held: &OnRecord) {
    let over = ctx.stamp().earlier(UNDER_WAY);
    let has_it = accounts.iter().filter(|account| {
        let owed = held.of(&account.id).and_then(|access| access.owed);
        account.access.administrator && owed.is_some_and(|since| since <= over)
    });
    for account in has_it.filter(|_| !ctx.dry_run) {
        let _ = crate::accesses::noted(ctx, account, &mut |access| access.owed = None);
    }
}

/// What is on record, once whatever the decline service recorded of claims and one-time codes
/// is in it, and whether that could be read and written down.
///
/// A rehearsal writes nothing and is answered with the same.
pub(crate) async fn claims_read(ctx: &Ctx) -> (OnRecord, bool) {
    let Some(service) = crate::app::invite::declining::here(ctx).await else {
        return (on_record(ctx), true);
    };
    let Ok(claims) = service.claims().await else {
        return (on_record(ctx), false);
    };
    let now = ctx.stamp();
    let kept = ctx.dry_run
        || record::changed(ctx, RECORD, &mut |held: &mut Accesses| {
            merged(held, &claims, now);
        })
        .is_ok();
    let held = match on_record(ctx) {
        OnRecord::Read(mut held) => {
            merged(&mut held, &claims, now);
            OnRecord::Read(held)
        }
        OnRecord::Missing => {
            let mut held = Accesses::default();
            merged(&mut held, &claims, now);
            OnRecord::Read(held)
        }
        unreadable @ OnRecord::Unreadable(_) => unreadable,
    };
    (held, kept)
}

/// Put the newest of `claims` on `held`, read at `now`: the last claim of each account, one
/// that was finished before one of the same moment that was not, and the last use of its code.
fn merged(held: &mut Accesses, claims: &Claims, now: Instant) {
    held.claims_read = Some(now);
    for claim in &claims.claims {
        let access = held.accounts.entry(claim.account.clone()).or_default();
        if access.name.is_empty() {
            access.name.clone_from(&claim.name);
        }
        let made = Chosen {
            at: Instant::from_seconds(claim.at),
            by: claim.by.into(),
            finished: claim.finished,
        };
        let newest = |chosen: Chosen| (chosen.at, chosen.finished);
        if access.chosen.is_none_or(|kept| newest(kept) < newest(made)) {
            access.chosen = Some(made);
        }
    }
    for code in &claims.codes {
        let access = held.accounts.entry(code.account.clone()).or_default();
        let at = Instant::from_seconds(code.at);
        access.code_used = access.code_used.max(Some(at));
    }
}

/// Whose password the media server says was changed since the offer on each account, for those
/// it could be asked of.
///
/// Asked once from the earliest offer. Where its record does not reach back that far each
/// account is asked from its own offer, so an old one leaves nobody else untold.
async fn changes(
    server: &dyn Household,
    accounts: &[Member],
    offers: &Offers,
) -> BTreeMap<String, PasswordsChanged> {
    let offered: BTreeMap<&String, Instant> = accounts
        .iter()
        .filter_map(|account| Some((&account.id, offers.get(&account.id)?.offered)))
        .collect();
    let Some(earliest) = offered.values().min().copied() else {
        return BTreeMap::new();
    };
    let Ok(all) = server.passwords_changed(earliest).await else {
        return BTreeMap::new();
    };
    let mut changes = BTreeMap::new();
    for (id, at) in offered {
        let since = if all.reaches_back || at == earliest {
            Ok(all.clone())
        } else {
            server.passwords_changed(at).await
        };
        changes.extend(since.ok().map(|since| (id.clone(), since)));
    }
    changes
}

/// How `account` stands.
fn stand(
    account: &Member,
    offers: &Offers,
    held: &OnRecord,
    changed: Option<&PasswordsChanged>,
    now: Instant,
) -> Stand {
    let access = held.of(&account.id);
    let Some(offer) = offers.get(&account.id) else {
        return if opens(account, access) {
            Stand::Open
        } else {
            match access.and_then(chosen_since_reset) {
                None if offers.cut_off(account) => Stand::Unsure,
                chosen => Stand::Theirs(chosen),
            }
        };
    };
    if offer.stage == Stage::Unfinished {
        return Stand::Out;
    }
    match taken_up(account, offer, held, changed, now) {
        TakenUp::Yes(chosen) if !chosen.finished => Stand::Unsure,
        TakenUp::Yes(_) if account.tells_password && !account.claimed => Stand::Open,
        TakenUp::Yes(chosen) => Stand::Theirs(Some(chosen)),
        TakenUp::Undated => Stand::Theirs(None),
        TakenUp::Late => Stand::Late,
        TakenUp::NotKnown => Stand::Unsure,
        TakenUp::No => {
            let used = access.and_then(|access| access.code_used);
            if used.is_some_and(|used| used >= offer.offered) {
                Stand::Code
            } else {
                Stand::Out
            }
        }
    }
}

/// How `account` stands where a service outside the stack holds the accounts: whether its person
/// accepted the share is that service's to say, and it says so of every account.
fn shared(account: &Member, offers: &Offers) -> Stand {
    if account.claimed {
        Stand::Theirs(None)
    } else if offers.contains_key(&account.id) {
        Stand::Out
    } else {
        Stand::Pending
    }
}

/// Whether `account`, which nobody was offered, opens without a password: as the media server
/// says where it tells, and as the doctor's last try found where it does not.
fn opens(account: &Member, access: Option<&Access>) -> bool {
    if account.tells_password {
        return !account.claimed;
    }
    access
        .and_then(counting)
        .is_some_and(|tried| tried.answered == Answered::Opens)
}

/// The doctor's last try, where nothing on record gave the account a password since.
pub(crate) fn counting(access: &Access) -> Option<Tried> {
    let chosen = access.chosen.map(|chosen| chosen.at);
    let since = chosen.max(access.reset);
    access
        .tried
        .clone()
        .filter(|tried| since.is_none_or(|since| tried.at > since))
}

/// The last password its person chose, where nobody gave the account another one since.
pub(crate) fn chosen_since_reset(access: &Access) -> Option<Chosen> {
    access
        .chosen
        .filter(|chosen| access.reset.is_none_or(|reset| chosen.at >= reset))
}

/// `account` last used when somebody last did: a try of the doctor's that opened it left a mark
/// of its own, and until the media server names a later one what it named before the try holds.
///
/// Where the try was cut off before its own mark was read, the server's word stands: an account
/// is then rather taken for one somebody used, which is never removed.
fn marked(mut account: Member, held: &OnRecord) -> Member {
    let tried = held
        .of(&account.id)
        .and_then(|access| access.tried.as_ref());
    let left = tried.and_then(|tried| Some((tried, tried.left?)));
    if let Some((tried, left)) = left
        && account.last_seen.max(account.last_signed_in) <= Some(left)
    {
        account.last_seen = tried.active_before;
        account.last_signed_in = tried.signed_in_before;
    }
    account
}

#[cfg(test)]
mod tests;
