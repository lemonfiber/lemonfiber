//! Finding out which accounts open without a password, by signing in to each once without one.
//!
//! Only in a run somebody started, and only where the media server does not say. What the server
//! says of an account's last use is on record before the try, since a try that opens an account
//! leaves a mark of its own there.

use std::time::Duration;

use crate::app::{members, Ctx, Diagnosing};
use crate::doctor::open_accounts::CHECK;
use crate::doctor::{Category, Narrowing};
use crate::instant::Instant;
use crate::invitation;
use crate::ports::service::{Household, Member, Opening};

use super::judging::{judged, Judged, Stand};
use super::{noted, Answered, OnRecord, Tried};

/// How long after a try an account is not tried again, in seconds.
const AGAIN_AFTER: u64 = 60 * 60;

/// How long one try may take.
const WITHIN: Duration = Duration::from_secs(20);

/// Try each account that is due, where `asked` is a run somebody started that reaches the
/// finding on them, and is no rehearsal. The names of those tried come back.
pub(crate) async fn asked_for(ctx: &Ctx, asked: &Diagnosing) -> Vec<String> {
    let reaches = match &asked.narrowing {
        Narrowing::Suite => true,
        Narrowing::Category(category) => *category == Category::Services,
        Narrowing::Check(name) => name.starts_with(CHECK),
    };
    if asked.by_hand && reaches && !ctx.dry_run {
        tried(ctx).await
    } else {
        Vec::new()
    }
}

/// Try every account that is due, having said so, and name each one tried. Nobody is tried
/// where a record that says who may be cannot be read.
async fn tried(ctx: &Ctx) -> Vec<String> {
    let mut names = Vec::new();
    let Some(server) = members::household(ctx).await else {
        return names;
    };
    let (Ok(offers), Ok(accounts)) = (invitation::on_record(ctx), server.household().await) else {
        return names;
    };
    let judged = judged(ctx, server.as_ref(), accounts, &offers).await;
    let due = due(&judged, ctx.stamp());
    if due.is_empty() {
        return names;
    }
    ctx.narrator
        .say(
            "The media server does not say who has a password, so each account is tried once \
             without one. That counts at the media server as a sign-in.",
        )
        .await;
    for account in due {
        let kept = judged.held.of(&account.id);
        let mark = kept.and_then(|kept| kept.tried.as_ref()?.left);
        let (signed_in, kept) = once(ctx, server.as_ref(), account, mark).await;
        if signed_in {
            names.push(account.name.clone());
        }
        if !kept {
            return names;
        }
    }
    names
}

/// The accounts of `judged` to try at `now`: each the server says nothing of, that can be signed
/// in to, that no invitation is open for and that was not tried within the hour. None where a
/// service outside the stack holds the accounts.
fn due(judged: &Judged, now: Instant) -> Vec<&Member> {
    if judged.outside.is_some() || matches!(judged.held, OnRecord::Unreadable(_)) {
        return Vec::new();
    }
    judged
        .accounts
        .iter()
        .filter(|account| !account.tells_password && !account.access.disabled)
        .filter(|account| {
            let stand = judged.stands.get(&account.id);
            matches!(stand, Some(Stand::Theirs(_) | Stand::Open))
        })
        .filter(|account| {
            let kept = judged.held.of(&account.id);
            let tried = kept.and_then(|kept| kept.tried.as_ref());
            tried.is_none_or(|tried| tried.at.later(AGAIN_AFTER) <= now)
        })
        .collect()
}

/// Try `account` once: whether it was tried, and whether that could be put on record. What the
/// server says of its last use is written down first, and where that cannot be, nothing is
/// tried. The `mark` an earlier try left stays on record until this one leaves its own.
async fn once(
    ctx: &Ctx,
    server: &dyn Household,
    account: &Member,
    mark: Option<Instant>,
) -> (bool, bool) {
    let mut try_ = Tried {
        at: ctx.stamp(),
        answered: Answered::Untried,
        because: Some("the try was cut off".to_owned()),
        signed_in_before: account.last_signed_in,
        active_before: account.last_seen,
        left: mark,
    };
    if noted(ctx, account, &mut |kept| kept.tried = Some(try_.clone())).is_err() {
        return (false, false);
    }
    let trying = server.opens_without_password(&account.id);
    let (answered, because) = match tokio::time::timeout(WITHIN, trying).await {
        Ok(Ok(Opening::Opens)) => (Answered::Opens, None),
        Ok(Ok(Opening::Asks)) => (Answered::Asks, None),
        Ok(Ok(Opening::Untried { because })) => (Answered::Untried, Some(because.to_string())),
        Ok(Err(failure)) => (Answered::Untried, Some(failure.to_string())),
        Err(_) => {
            let late = "the media server did not answer in time".to_owned();
            (Answered::Untried, Some(late))
        }
    };
    if answered == Answered::Opens {
        try_.left = last_used(server, &account.id).await.or(mark);
    }
    try_.answered = answered;
    try_.because = because;
    let kept = noted(ctx, account, &mut |kept| kept.tried = Some(try_.clone())).is_ok();
    (true, kept)
}

/// When the server says the account `id` was last used.
async fn last_used(server: &dyn Household, id: &str) -> Option<Instant> {
    let accounts = server.household().await.ok()?;
    let account = accounts.into_iter().find(|account| account.id == id)?;
    account.last_seen.max(account.last_signed_in)
}

#[cfg(test)]
mod tests;
