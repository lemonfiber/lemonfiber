//! Undoing an update of a plugin: the version it replaced put back on, running, with the data
//! it had, as an update puts a version on.
//!
//! The same swap as an update makes, with the version kept as its source ([`super::aside`]):
//! the version that goes is kept first, the one that comes back is held to its own proofs
//! and to the stack's checks, and where they do not hold the other is put on again. No
//! recipe runs.

use futures_util::future::BoxFuture;

use crate::app::putting_back::{Noted, Reversal};
use crate::app::Ctx;
use crate::error::Problem;
use crate::instant::Instant;
use crate::journal::{Action, Change, Kind, Undo};
use crate::plugin::{Installed, Placed};
use crate::rollback::Standing;

use super::aside::{Aside, Returning};
use super::updating::{holds_accounts, swapped, Swapping};

mod judging;
mod refused;

use judging::{judged, Judged};

/// The change on `changes` that says a plugin was updated at `at`: nothing where the run of
/// that moment updated none, or moved one of the stack's own guards, which is never undone.
pub(crate) fn updated(changes: &[Change], at: Instant) -> Option<&Change> {
    let mut run = changes.iter().filter(|change| change.at == at);
    let moved = run
        .clone()
        .any(|change| matches!(change.kind, Kind::MovedInPlace { .. }));
    run.find(|change| !moved && matches!(change.kind, Kind::Updated { .. }))
}

/// What undoing `change` comes to where it is an update of a plugin whose earlier version is
/// kept: which data goes back, and what does not come with it.
pub(crate) fn standing(ctx: &Ctx, change: &Change) -> Option<Standing> {
    if !matches!(change.kind, Kind::Updated { .. }) {
        return None;
    }
    let (aside, _) = super::aside::earlier(ctx, &change.target, change.at)?;
    let said: Vec<String> = data(&aside)
        .into_iter()
        .map(|one| format!("{}: {}", one.target, one.because))
        .collect();
    Some(Standing::partly(&said.join("; "), None))
}

/// What becomes of the data of each service of the version `aside` kept.
fn data(aside: &Aside) -> Vec<Noted> {
    let moment = aside.stamp.said();
    let accounts = if holds_accounts(&aside.was) {
        "; accounts, passwords and limits changed in it since go back too"
    } else {
        ""
    };
    let said = |placed: &Placed| Noted {
        target: placed.service.clone(),
        because: if aside.state.contains(&placed.service) {
            format!(
                "its data goes back to {moment}, just before the update, and what it stored \
                 since is set aside until this is undone{accounts}"
            )
        } else {
            "its data stays as it is".to_owned()
        },
    };
    aside.was.services.iter().map(said).collect()
}

/// Undo the update `change` says: put the version it replaced back on, or say what doing so
/// would come to on a rehearsal.
///
/// # Errors
///
/// Every refusal made before anything stops, and where the earlier version did not hold,
/// with the version it was to replace put on again.
pub(crate) fn undone<'a>(
    ctx: &'a Ctx,
    change: &'a Change,
) -> BoxFuture<'a, Result<Reversal, Box<Problem>>> {
    Box::pin(put_back(ctx, change))
}

/// [`undone`], step by step.
async fn put_back(ctx: &Ctx, change: &Change) -> Result<Reversal, Box<Problem>> {
    let mut judged = judged(ctx, change).await?;
    let noted = data(&judged.aside);
    if ctx.dry_run {
        return Ok(reported(&judged, noted, true));
    }
    judging::fetched(ctx, change, &judged.missing).await?;
    let returning = Returning {
        aside: &judged.aside,
        at: &judged.at,
    };
    let consent = super::Consent::default();
    let (from, to) = (&judged.now.version, &judged.would.version);
    let told: Vec<String> = noted
        .iter()
        .map(|one| format!("{}: {}", one.target, one.because))
        .collect();
    let saying = format!(
        "putting {} back from {from} to {to} stops {} while it comes on. {}",
        change.target,
        super::offering::stopping(&judged.now).join(", "),
        told.join(". ")
    );
    let swapping = Swapping {
        held: &judged.held,
        manifest: &judged.manifest,
        source: &returning.shipped(),
        stack: &judged.stack,
        stack_manifest: &judged.stack_manifest,
        stamp: super::aside::moment(ctx),
        consent: &consent,
        saying: &saying,
        returning: Some(&returning),
    };
    let versions = (&judged.now, &mut judged.would);
    match swapped(ctx, &swapping, versions, &mut judged.account).await? {
        Some(after) => {
            let (stack, would) = (&judged.stack_manifest, &judged.would);
            let mut noted = noted;
            let reached = super::granting::reaching::reconnected(ctx, stack, &after, would).await;
            noted.extend(reached.into_iter().flat_map(|core| {
                core.closed
                    .into_iter()
                    .chain(core.owed)
                    .map(|because| Noted {
                        target: would.plugin.clone(),
                        because,
                    })
            }));
            Ok(reported(&judged, noted, false))
        }
        None => Err(Box::new(refused::unheld(change, &judged.account))),
    }
}

/// What putting `judged` back came to, or would come to where `rehearsed`, `noted` saying
/// what becomes of its data.
fn reported(judged: &Judged, mut noted: Vec<Noted>, rehearsed: bool) -> Reversal {
    let (now, would) = (&judged.now, &judged.would);
    if !judged.aside.state.is_empty() {
        noted.push(Noted {
            target: would.plugin.clone(),
            because: format!(
                "what other services were given in it since is gone from it: {} seed gives it again",
                crate::PRODUCT
            ),
        });
    }
    let new = |one: &Installed, other: &Installed| {
        let held = one.granted.iter();
        held.filter(|grant| !other.granted.iter().any(|it| it.alike(grant)))
            .cloned()
            .collect::<Vec<_>>()
    };
    Reversal {
        reversed: vec![Undo {
            target: would.plugin.clone(),
            action: Action::Repin {
                previous: would.version.clone(),
                current: now.version.clone(),
            },
        }],
        left: judged.account.went_back.left.clone(),
        noted,
        rehearsed,
        ended: new(now, would)
            .iter()
            .map(|grant| crate::credential::Ended::of(&now.plugin, grant))
            .collect(),
        given: new(would, now)
            .iter()
            .map(|grant| crate::credential::Granted::of(&now.plugin, grant))
            .collect(),
    }
}
