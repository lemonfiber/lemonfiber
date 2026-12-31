//! Undoing an update of a plugin: the version it replaced put back on, running, with the data
//! it had, as an update puts a version on.
//!
//! The same swap as an update makes, with the version kept as its source ([`super::aside`]):
//! the version that goes is kept first, the one that comes back is held to its own proofs
//! and to the stack's checks, and where they do not hold the other is put on again. No
//! recipe runs.

use futures_util::future::BoxFuture;

use crate::app::engine::{self, Claim};
use crate::app::putting_back::{Noted, Reversal};
use crate::app::staying::holds_accounts;
use crate::app::Ctx;
use crate::error::Problem;
use crate::instant::Instant;
use crate::journal::{Action, Change, Kind, Undo};
use crate::model::{UndoneService, UndoneUpdate};
use crate::plugin::Placed;

use super::aside::{Aside, Returning};
use super::updating::{swapped, Swapped, Swapping};

mod judging;
mod refused;

use judging::{judged, Judged};
pub(super) use refused::cannot;

/// The change on `changes` that says a plugin was updated at `at`: nothing where the run of
/// that moment updated none, or moved one of the stack's own guards, which is never undone.
pub(crate) fn updated(changes: &[Change], at: Instant) -> Option<&Change> {
    let mut run = changes.iter().filter(|change| change.at == at);
    let moved = run
        .clone()
        .any(|change| matches!(change.kind, Kind::MovedInPlace { .. }));
    run.find(|change| !moved && matches!(change.kind, Kind::Updated { .. }))
}

/// What undoing `change` comes to where it is an update of a plugin on `changes` whose
/// earlier version is kept: nothing where it is anything else, or cannot be undone.
pub(crate) fn undoable(ctx: &Ctx, changes: &[Change], change: &Change) -> Option<UndoneUpdate> {
    updated(changes, change.at).filter(|one| *one == change)?;
    let (aside, _) = super::aside::earlier(ctx, &change.target, change.at)?;
    Some(comes_to(&aside))
}

/// What putting the version `aside` kept back does with its versions and its data.
fn comes_to(aside: &Aside) -> UndoneUpdate {
    let accounts = holds_accounts(&aside.was);
    let service = |placed: &Placed| {
        let returns = aside.state.contains_key(&placed.service);
        UndoneService {
            service: placed.service.clone(),
            goes_back_to: returns.then_some(aside.stamp),
            accounts: returns && accounts,
        }
    };
    UndoneUpdate {
        plugin: aside.was.plugin.clone(),
        from: aside.to.version.clone(),
        to: aside.was.version.clone(),
        services: aside.was.services.iter().map(service).collect(),
    }
}

/// Undo the update `change` says: put the version it replaced back on, or say what doing so
/// would come to on a rehearsal.
///
/// # Errors
///
/// Every refusal made before anything stops, a scheduled run of either version that does not
/// end among them, and where the earlier version did not hold, with the version it was to
/// replace put on again.
pub(crate) fn undone<'a>(
    ctx: &'a Ctx,
    change: &'a Change,
) -> BoxFuture<'a, Result<Reversal, Box<Problem>>> {
    Box::pin(followed(ctx, change))
}

/// [`undone`], with the ports the proxy publishes brought in step after it.
async fn followed(ctx: &Ctx, change: &Change) -> Result<Reversal, Box<Problem>> {
    let before = super::read_or_empty(ctx).installed().to_vec();
    let undone = alone(ctx, change).await;
    let ports = Box::pin(crate::seed::run::republished_since(ctx, &before)).await;
    match undone {
        Ok(mut undone) => {
            undone.unsettled.extend(ports);
            Ok(undone)
        }
        Err(refused) => {
            crate::seed::run::aloud(ctx, ports.as_slice()).await;
            Err(refused)
        }
    }
}

/// What an undo of an update is called where it holds the stack.
const UNDO: &str = "undo of a plugin update";

/// [`undone`], holding the stack while it works.
async fn alone(ctx: &Ctx, change: &Change) -> Result<Reversal, Box<Problem>> {
    let claim = engine::claimed(ctx, UNDO).await?;
    let undone = Box::pin(async {
        super::aside::mended_under(ctx, &claim).await?;
        put_back(ctx, &claim, change).await
    })
    .await;
    engine::released(claim).await;
    undone
}

/// [`undone`], step by step.
async fn put_back(ctx: &Ctx, claim: &Claim, change: &Change) -> Result<Reversal, Box<Problem>> {
    let mut judged = judged(ctx, change).await?;
    let update = comes_to(&judged.aside);
    if ctx.dry_run {
        let mut left = judged.held.clone();
        left.replace(judged.would.clone());
        return Ok(Reversal {
            watched: crate::seed::run::losing(ctx, &left).await,
            ..reported(&judged, update, true)
        });
    }
    let _rested = super::holding::quiet(ctx, claim, UNDO, [&judged.now, &judged.would]).await?;
    let returning = Returning {
        aside: &judged.aside,
        at: &judged.at,
    };
    let consent = super::Consent::default();
    let (from, to) = (&judged.now.version, &judged.would.version);
    let saying = format!(
        "putting {} back from {from} to {to}: {}",
        change.target,
        update
            .said()
            .into_iter()
            .chain(judged.stops.iter().map(|one| one.because.clone()))
            .chain(judged.leaves.iter().map(|one| one.because.clone()))
            .collect::<Vec<_>>()
            .join(". ")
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
        Swapped::On { followed, said, .. } => {
            let would = &judged.would;
            let reached = super::granting::reaching::let_in(ctx, would, &[]).await;
            let closed = reached.and_then(|core| core.closed);
            let mut undone = reported(&judged, update, false);
            undone.noted.extend(said);
            undone.noted.extend(still_closed(&would.plugin, closed));
            undone.unsettled = followed.unsettled;
            undone.watched = followed.watched;
            Ok(undone)
        }
        Swapped::Back(out) => {
            let ended = (out.shut.as_slice(), out.is_lasting);
            let refused = Box::new(refused::unheld(change, &judged.account, ended));
            Err(super::granting::keys::unkeyed(ctx, &judged.now, refused))
        }
    }
}

/// What is said of `plugin`, whose fence was not opened again for the reason `closed` says.
fn still_closed(plugin: &str, closed: Option<String>) -> Option<Noted> {
    Some(Noted {
        target: plugin.to_owned(),
        because: closed?,
    })
}

/// What putting `judged` back came to, or would come to where `rehearsed`, `update` saying
/// what becomes of its versions and its data.
fn reported(judged: &Judged, update: UndoneUpdate, rehearsed: bool) -> Reversal {
    let (now, would) = (&judged.now, &judged.would);
    let stops = judged.stops.iter().filter(|_| rehearsed);
    let mut noted: Vec<Noted> = stops.chain(&judged.leaves).cloned().collect();
    if !judged.aside.state.is_empty() {
        noted.push(Noted {
            target: would.plugin.clone(),
            because: format!(
                "what other services were given in it since is gone from it: {} seed gives it again",
                crate::PRODUCT
            ),
        });
        noted.extend(judged.said.iter().cloned());
    }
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
        update: Some(update),
        rehearsed,
        ended: super::granting::unkept(now, &would.granted),
        given: super::granting::given_since(would, &now.granted),
        unsettled: Vec::new(),
        watched: None,
    }
}
