//! The locks the media server put on accounts for wrong passwords, as the decline service
//! keeps them.

use std::collections::BTreeMap;

use lemonfiber_contract::capabilities::invite::decline;

use crate::app::invite::declining;
use crate::app::targets::fillers_here;
use crate::app::Ctx;
use crate::household::locked::{
    asked, closed, resets, same_account, Against, Asked, Closed, Stands,
};
use crate::instant::Instant;
use crate::model::{LockedHow, MemberEntry, MemberLocked};
use crate::ports::service::Member;

/// Said where the decline service would not say which accounts were locked.
const UNREAD: &str = "the decline service did not say which accounts were locked after wrong \
    passwords, so somebody who is locked out may not be shown as that";

/// The lock on each of `accounts` put into `entries`, by the account's id, with what could not
/// be told added to `noted`.
pub(super) async fn gathered(
    ctx: &Ctx,
    accounts: &[Member],
    entries: &mut BTreeMap<String, MemberEntry>,
    noted: &mut Vec<String>,
) {
    let locks = match here(ctx).await {
        Asked::NotNeeded => return,
        Asked::Unanswered => {
            noted.push(UNREAD.to_owned());
            return;
        }
        Asked::Read(locks) => locks,
    };
    let against = Against {
        accounts: Some(accounts),
        resets: &resets(ctx),
        now: ctx.stamp(),
    };
    for one in closed(&locks.locks, &against) {
        put(&one, accounts, entries);
    }
    noted.extend(locks.unlooked_since.map(unlooked));
}

/// What the decline service of this stack answered about locks, not needed where the stack
/// runs none.
pub(crate) async fn here(ctx: &Ctx) -> Asked {
    let runs_one = ctx
        .stack
        .checked_manifest(ctx.today())
        .is_ok_and(|manifest| {
            fillers_here(ctx, &manifest)
                .filling(decline::CAPABILITY)
                .is_some()
        });
    if !runs_one {
        return Asked::NotNeeded;
    }
    match declining::here(ctx).await {
        Some(service) => asked(service.as_ref()).await,
        None => Asked::Unanswered,
    }
}

/// `one` put into the entry of the account it is on.
fn put(one: &Closed<'_>, accounts: &[Member], entries: &mut BTreeMap<String, MemberEntry>) {
    let on = accounts
        .iter()
        .filter(|account| same_account(&account.id, &one.lock.account));
    for account in on {
        entries.entry(account.id.clone()).or_default().locked = Some(shown(one));
    }
}

/// `one` as the operator is told it.
fn shown(one: &Closed<'_>) -> MemberLocked {
    MemberLocked {
        at: Instant::from_seconds(one.lock.at),
        until: Instant::from_seconds(one.lock.until),
        standing: match one.stands {
            Stands::Held | Stands::LeftClosed => LockedHow::Held,
            Stands::SwitchedOff => LockedHow::LeftOff,
            Stands::NotTold(_) => LockedHow::NotTold,
        },
        said: one.said(),
    }
}

/// Said where nobody could look for locks since `since`.
fn unlooked(since: u64) -> String {
    format!(
        "nobody could look for locked accounts since {}, so somebody locked out since then may \
         not be shown as that",
        Instant::from_seconds(since).said()
    )
}

#[cfg(test)]
mod tests;
