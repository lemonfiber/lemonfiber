//! Taking out of the connected server what lemonfiber made there: the people named, the keys, and
//! its own account last.

use lemonfiber_contract::capabilities::server::connect;

use super::staying::made_there;
use super::{changed, Candidate};
use crate::app::targets::connected::{filed_for, recorded, Account, Connected};
use crate::app::Ctx;
use crate::error::Problem;
use crate::model::ConnectionLeft;
use crate::ports::service::{Connecting as _, Failure};

/// What taking out what lemonfiber made there came to.
#[derive(Default)]
pub(super) struct Out {
    /// What is there still.
    pub(super) there_still: Vec<ConnectionLeft>,
    /// lemonfiber's own account, where it is taken for removed and was not seen to be.
    pub(super) taken_for_gone: Option<ConnectionLeft>,
}

/// What was made there since `before` was read, by whatever asked for it before the leave was
/// written down: each key and each person, and none of `there_still`.
pub(super) fn made_since(
    ctx: &Ctx,
    before: &Connected,
    there_still: &[ConnectionLeft],
) -> Result<Vec<ConnectionLeft>, Box<Problem>> {
    let Some(now) = recorded(ctx)? else {
        return Ok(Vec::new());
    };
    let keys = now.keys.iter().map(|key| &key.app);
    let people = now
        .people
        .iter()
        .filter(|one| before.people.iter().all(|known| known.id != one.id))
        .map(|one| &one.name);
    Ok(keys
        .chain(people)
        .filter(|what| there_still.iter().all(|one| one.what != **what))
        .map(|what| ConnectionLeft {
            what: what.clone(),
            why: MADE_SINCE.to_owned(),
        })
        .collect())
}

/// Why something is there still that was made while the server was being left.
const MADE_SINCE: &str = "it was made while the server was being left. Do this again";

/// Take out what lemonfiber made there, as the record says it is being left, and answer
/// what is there still. lemonfiber's own account goes only once nothing else is left, as the
/// record says when it is about to.
pub(super) async fn taken_out(
    ctx: &Ctx,
    candidate: &Candidate,
    adapter: &connect::Adapter,
) -> Result<Out, Box<Problem>> {
    let Some(connected) = recorded(ctx)? else {
        return Ok(Out::default());
    };
    let going = connected.leaving.clone().unwrap_or_default();
    let mut there_still = without_people(ctx, candidate, &connected, &going).await;
    there_still.extend(without_keys(ctx, candidate, &connected).await);
    there_still.extend(made_since(ctx, &connected, &there_still)?);
    let Some(account) = connected.account.filter(|_| there_still.is_empty()) else {
        return Ok(Out {
            there_still,
            taken_for_gone: None,
        });
    };
    without_own(ctx, adapter, &account, connected.own_going).await
}

/// Remove lemonfiber's own `account`, and answer whether it is there still. One an earlier run
/// asked to be removed, as `asked_before` says, and that can sign in no more, is taken for gone.
async fn without_own(
    ctx: &Ctx,
    adapter: &connect::Adapter,
    account: &Account,
    asked_before: bool,
) -> Result<Out, Box<Problem>> {
    changed(ctx, &mut |connected| connected.own_going = true)?;
    let failure = match adapter.leave(&account.id).await {
        Ok(()) => return Ok(Out::default()),
        Err(failure) => failure,
    };
    if matches!(failure, Failure::Unauthorised { .. }) {
        if asked_before {
            ctx.narrator
                .say(&format!("{}: {TAKEN_FOR_GONE}", account.name))
                .await;
            return Ok(Out {
                there_still: Vec::new(),
                taken_for_gone: Some(ConnectionLeft {
                    what: account.name.clone(),
                    why: TAKEN_FOR_GONE.to_owned(),
                }),
            });
        }
        changed(ctx, &mut |connected| connected.own_going = false)?;
    }
    Ok(Out {
        there_still: vec![still(&account.name, &failure)],
        taken_for_gone: None,
    })
}

/// What is said of lemonfiber's own account where its removal was asked for by a run that was cut
/// off.
const TAKEN_FOR_GONE: &str = "your server was asked to remove it before and lets it sign in no \
                              more, so it is taken for removed. Look whether it is gone";

/// Remove the accounts of `going` that are there, and answer whose are there still.
async fn without_people(
    ctx: &Ctx,
    candidate: &Candidate,
    connected: &Connected,
    going: &[String],
) -> Vec<ConnectionLeft> {
    let leaving = connected
        .people
        .iter()
        .filter(|one| going.contains(&one.id));
    let leaving: Vec<&Account> = leaving.collect();
    if leaving.is_empty() {
        return Vec::new();
    }
    let Some(household) = candidate.server.identifying(ctx).await else {
        return leaving.iter().map(|one| unasked(&one.name)).collect();
    };
    let there = match household.household().await {
        Ok(there) => there,
        Err(failure) => {
            return leaving
                .iter()
                .map(|one| still(&one.name, &failure))
                .collect()
        }
    };
    let mut there_still = Vec::new();
    for one in leaving {
        if there.iter().any(|member| member.id == one.id) {
            if let Err(failure) = household.withdraw(&one.id).await {
                there_still.push(still(&one.name, &failure));
            }
        }
    }
    there_still
}

/// Revoke the keys lemonfiber made there, and answer which are there still.
async fn without_keys(
    ctx: &Ctx,
    candidate: &Candidate,
    connected: &Connected,
) -> Vec<ConnectionLeft> {
    if connected.keys.is_empty() {
        return Vec::new();
    }
    let Some(server) = candidate.server.administering(ctx).await else {
        return connected.keys.iter().map(|key| unasked(&key.app)).collect();
    };
    let mut there_still = Vec::new();
    for key in &connected.keys {
        let app = filed_for(&key.app, &connected.mark);
        let revoked = match server.filed_as(app).await {
            Ok(held) => {
                let mut revoked = Ok(());
                for held in held {
                    revoked = revoked.and(server.revoke(&held).await);
                }
                revoked
            }
            Err(failure) => Err(failure),
        };
        if let Err(failure) = revoked {
            there_still.push(still(&key.app, &failure));
        }
    }
    there_still
}

/// `what`, there still since the server could not be asked to take it out.
fn unasked(what: &str) -> ConnectionLeft {
    ConnectionLeft {
        what: what.to_owned(),
        why: UNASKED.to_owned(),
    }
}

/// `what`, there still for `failure`.
fn still(what: &str, failure: &Failure) -> ConnectionLeft {
    ConnectionLeft {
        what: what.to_owned(),
        why: failure.to_string(),
    }
}

/// Everything lemonfiber made there, left because the server does not answer.
pub(super) fn all_of_it(connected: &Connected, account: &Account) -> Vec<ConnectionLeft> {
    made_there(connected, account)
        .into_iter()
        .map(|what| ConnectionLeft {
            what,
            why: NOT_ANSWERING.to_owned(),
        })
        .collect()
}

/// Why something is there still where the server could not be asked to take it out.
const UNASKED: &str = "the server could not be asked to take it out";

/// Why what lemonfiber made at a server that is forgotten is there still.
const NOT_ANSWERING: &str = "the server did not answer, so nothing was taken out of it";
