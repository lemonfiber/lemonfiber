//! Where each account stands: an invitation out or run out, a member, or switched off.
//!
//! **An invitation taken back is still one that ran out.** The decline service takes an
//! invitation back the minute its window closes: an account nobody was seen in is
//! removed, and a reset is switched off. Neither is a member who vanished or one the
//! operator suspended, so a switched-off account whose offer ran out reads as expired, and
//! a removed one is still listed, as expired, until the next invitation is recorded.
//!
//! Apart from the reading because it is the one part of it that reads the household's
//! invitations the way an offer does — the same dates, the same window, the same rule that
//! only an account this program offered is an invitation — and a second copy of that rule
//! here would be one able to call an invitation standing that the next offer takes back.

use std::collections::{BTreeMap, BTreeSet};

use crate::app::Ctx;
use crate::invitation::{
    closed, lapsed_unseen, offered, run_out, Offers, Seen, Spent, HOURS_OF_RECORD, HOURS_TO_CLAIM,
    RECORD,
};
use crate::model::MemberStanding;
use crate::ports::service::{Access, Member};

/// Where the invitations of a household stand, by the account's id.
#[derive(Debug, Default)]
pub(super) struct Invitations {
    /// The ones that ran out, read before any was taken back, so this reading still says
    /// what it found.
    pub(super) expired: BTreeSet<String>,
    /// The accounts with no password that are no invitation of this program's.
    pub(super) open: BTreeSet<String>,
    /// The ones the invitee declined.
    pub(super) declined: BTreeSet<String>,
    /// The accounts the decline service removed when their window closed, as they are
    /// listed in their place: unclaimed, switched off, able to watch nothing.
    pub(super) removed: Vec<Member>,
}

/// Where the invitations among the accounts `seen` stand, with what has run out taken back.
pub(super) async fn invitations(
    ctx: &Ctx,
    server: &dyn crate::ports::service::Household,
    seen: &Seen<'_>,
    findings: &mut Vec<String>,
) -> Invitations {
    let accounts = seen.household;
    let Judged { spent, mut open } = judged(ctx, server, accounts, findings).await;
    let declined = declined(ctx, server, accounts, findings).await;
    let offers: Offers = crate::app::record::beside(ctx, RECORD);
    let removed = crate::app::invite::declining::removed_at_lapse(ctx, &offers).await;
    close_taken_up(ctx, seen, &removed);
    open.retain(|id| !declined.contains(id));
    findings.extend(
        accounts
            .iter()
            .filter(|account| open.contains(&account.id))
            .map(left_open),
    );
    findings.extend(
        accounts
            .iter()
            .filter(|one| runs_it_openly(one))
            .map(run_openly),
    );
    taken_back(ctx, server, &spent, &declined, findings).await;
    let mut expired: BTreeSet<String> = spent.every().map(|gone| gone.member.id.clone()).collect();
    expired.extend(switched_off_at_lapse(accounts, &offers, ctx.stamp()));
    expired.extend(removed.keys().cloned());
    Invitations {
        expired,
        open,
        declined,
        removed: listed_as_removed(accounts, removed),
    }
}

/// The switched-off accounts whose offer ran out before anybody claimed it.
///
/// Whoever switched one off — the decline service at its lapse, or a sweep here — it is
/// an invitation that ran out, and the operator's next move is the same one: offer it
/// again.
fn switched_off_at_lapse<'a>(
    accounts: &'a [Member],
    offers: &'a Offers,
    now: crate::instant::Instant,
) -> impl Iterator<Item = String> + 'a {
    accounts
        .iter()
        .filter(move |account| {
            !account.claimed
                && account.access.disabled
                && !account.access.administrator
                && lapsed_unseen(offers, &account.id, now)
        })
        .map(|account| account.id.clone())
}

/// The removed accounts the media server no longer holds, each as the account it was.
fn listed_as_removed(accounts: &[Member], removed: BTreeMap<String, String>) -> Vec<Member> {
    removed
        .into_iter()
        .filter(|(id, _)| !accounts.iter().any(|held| &held.id == id))
        .map(|(id, name)| Member {
            id,
            name,
            claimed: false,
            tells_password: false,
            last_signed_in: None,
            access: Access {
                disabled: true,
                ..Access::default()
            },
            last_seen: None,
        })
        .collect()
}

/// What was read of the accounts with no password.
#[derive(Default)]
struct Judged {
    /// The invitations that have run out.
    spent: Spent,
    /// The accounts that are no invitation of this program's.
    open: BTreeSet<String>,
}

/// The accounts with no password, judged against what this program offered.
///
/// Read only where there is one to judge. Where the media server's record of when passwords
/// moved will not answer, nothing is called run out and the reading says why: that record is
/// what tells an account still as it was offered from one somebody has had since.
async fn judged(
    ctx: &Ctx,
    server: &dyn crate::ports::service::Household,
    accounts: &[Member],
    findings: &mut Vec<String>,
) -> Judged {
    if accounts.iter().all(|account| account.claimed) {
        return Judged::default();
    }
    let offers: Offers = crate::app::record::beside(ctx, RECORD);
    let records = server.when_invited(ctx.hours_ago(HOURS_OF_RECORD)).await;
    let waiting = offered(
        accounts.to_vec(),
        records.as_deref().unwrap_or_default(),
        &offers,
    );
    let spent = if records.is_ok() {
        run_out(&waiting, ctx.hours_ago(HOURS_TO_CLAIM))
    } else {
        findings.push(
            "when the invitations were offered could not be read, so none of them is shown \
             as run out"
                .to_owned(),
        );
        Spent::default()
    };
    let open = waiting
        .into_iter()
        .filter(|one| one.at.is_none())
        .map(|one| one.member.id)
        .collect();
    Judged { spent, open }
}

/// What the operator is told of an account nobody has claimed that is no invitation of this
/// program's.
fn left_open(account: &Member) -> String {
    let name = &account.name;
    format!(
        "nobody has claimed {name}'s account, and lemonfiber has no invitation out for it, so \
         it leaves the account as it is. Where people sign in to the media server with a \
         password, this account has none, and anybody who knows the name can sign in as \
         {name}: set a password for it in the media server, reissue {name} so that whoever \
         holds the account sets one, or remove {name} if nobody uses it"
    )
}

/// Whether this account administers the media server with no password on it.
const fn runs_it_openly(account: &Member) -> bool {
    account.access.administrator && !account.claimed && !account.access.disabled
}

/// What the operator is told of an administrator with no password.
fn run_openly(account: &Member) -> String {
    let name = &account.name;
    format!(
        "{name} administers the media server and has no password, so anybody who knows the name \
         can change everything on it. Set a password for {name} in the media server"
    )
}

/// Take back the invitations that have run out, the way an offer sweeps them, and say
/// which could not be.
///
/// Tidying rather than protection: an invitation that ran out is refused at the door
/// whether or not this ever runs. What it adds is the media server refusing it too, and
/// it does that the moment anybody reads the household rather than waiting for the next
/// invitation. A declined one is left for the operator, as an offer leaves it, and a
/// rehearsal takes back nothing.
async fn taken_back(
    ctx: &Ctx,
    server: &dyn crate::ports::service::Household,
    spent: &Spent,
    declined: &BTreeSet<String>,
    findings: &mut Vec<String>,
) {
    if ctx.dry_run {
        return;
    }
    let keep = |gone: &crate::invitation::Offered| !declined.contains(&gone.member.id);
    let due = Spent {
        withdrawn: spent
            .withdrawn
            .iter()
            .filter(|gone| keep(gone))
            .cloned()
            .collect(),
        suspended: spent
            .suspended
            .iter()
            .filter(|gone| keep(gone))
            .cloned()
            .collect(),
    };
    let taken = crate::app::invite::standing::take_back(ctx, server, &due).await;
    findings.extend(taken.refused.into_iter().map(|name| {
        format!(
            "{name}'s invitation ran out and could not be taken back, so it can still be claimed"
        )
    }));
}

/// Take off the record every offer seen taken up while it still stood.
///
/// Seen here because this reading holds both halves at once: what was offered, and which
/// accounts were claimed after that. An offer recorded since is not one it can judge. One
/// taken up in time is closed so the door never judges it against its offer; one claimed only
/// after it ran out is kept, which is what keeps it refused there. One the decline service
/// removed at its lapse is kept too, so it is still listed as run out; the next offer takes it
/// off. A rehearsal writes nothing.
fn close_taken_up(ctx: &Ctx, seen: &Seen<'_>, removed: &BTreeMap<String, String>) {
    let judged: Offers = seen
        .offers
        .iter()
        .filter(|(id, _)| !removed.contains_key(*id))
        .map(|(id, offer)| (id.clone(), offer.clone()))
        .collect();
    if ctx.dry_run || judged.is_empty() {
        return;
    }
    let seen = Seen {
        offers: &judged,
        ..*seen
    };
    let now = ctx.stamp();
    let _ = crate::app::record::changed(ctx, RECORD, &mut |offers: &mut Offers| {
        closed(offers, &seen, now);
    });
}

/// The accounts whose invitation was declined, switched off where the decline service
/// could not do it itself.
///
/// A refusal recorded against an account still switched on is one whose write did not
/// land; this reading holds the administrator's session, so it switches the account off
/// rather than leave a declined invitation claimable. One it cannot switch off is said.
/// One that administers the media server is left as it is. A rehearsal switches nothing
/// off: the account is still reported as declined.
async fn declined(
    ctx: &Ctx,
    server: &dyn crate::ports::service::Household,
    accounts: &[Member],
    findings: &mut Vec<String>,
) -> BTreeSet<String> {
    let offers: Offers = crate::app::record::beside(ctx, RECORD);
    let declined = crate::app::invite::declining::declined(ctx, &offers).await;
    for account in accounts {
        if !ctx.dry_run
            && declined.contains(&account.id)
            && !account.claimed
            && !account.access.disabled
            && !account.access.administrator
            && server.suspend(&account.id).await.is_err()
        {
            findings.push(format!(
                "{} declined their invitation and the account could not be switched off, so \
                 it can still be claimed",
                account.name
            ));
        }
    }
    declined
}

/// Where this account stands, given where the household's invitations do.
///
/// Declined first, because the person said so and the account is kept for that reason:
/// switched off by the decline service, or about to be. Then run out, because an
/// invitation taken back at its lapse is switched off or gone and is still one nobody
/// took up. Then switched off, because it overrides the rest: an account nobody can sign
/// in to is neither a member who can nor an invitation somebody could take up. An account
/// with no password that is no invitation is one its holder signs in to as it is.
pub(super) fn standing(account: &Member, among: &Invitations) -> MemberStanding {
    if !account.claimed && among.declined.contains(&account.id) {
        MemberStanding::Declined
    } else if !account.claimed && among.expired.contains(&account.id) {
        MemberStanding::Expired
    } else if account.access.disabled {
        MemberStanding::Suspended
    } else if account.claimed || account.access.administrator || among.open.contains(&account.id) {
        MemberStanding::Active
    } else {
        MemberStanding::Invited
    }
}

#[cfg(test)]
mod tests;
