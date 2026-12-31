//! An operator ruling on an ask for music or books the core keeps, and asking the curator
//! for one once nothing stands in its way.

use std::path::PathBuf;

use super::store::{self, Ask, Standing};
use super::{Collector, Medium, Reference, Unit};
use crate::app::Ctx;
use crate::asking::NOTHING_DECIDED;
use crate::config::paths::ASKS;
use crate::config::store::Failure;
use crate::error::codes::quota::UNREACHABLE;
use crate::error::{Diagnose, Problem, Remedy};
use crate::household::State;
use crate::instant::Instant;
use crate::model::{MemberRequest, TitleKind, TitleUnit};
use crate::ports::service::{CandidateState, Left};

/// Where the asks are kept.
///
/// # Errors
///
/// Where there is nowhere configured to keep them.
pub(crate) fn kept_at(ctx: &Ctx) -> Result<PathBuf, Box<Problem>> {
    crate::app::targets::beside_env(ctx, ASKS).ok_or_else(|| Box::new(Failure::Nowhere.problem()))
}

/// Every ask kept but those withdrawn, and none where nothing is kept or nowhere is
/// configured to keep it.
pub(crate) fn every(ctx: &Ctx) -> Vec<Ask> {
    crate::app::targets::beside_env(ctx, ASKS)
        .and_then(|path| store::kept(&path).ok())
        .map(|kept| {
            kept.asks
                .into_iter()
                .filter(|ask| ask.standing != Standing::Withdrawn)
                .collect()
        })
        .unwrap_or_default()
}

/// The name of every ask withdrawn from the household list.
pub(crate) fn withdrawn(ctx: &Ctx) -> Vec<String> {
    crate::app::targets::beside_env(ctx, ASKS)
        .and_then(|path| store::kept(&path).ok())
        .map(|kept| {
            kept.asks
                .iter()
                .filter(|ask| ask.standing == Standing::Withdrawn)
                .map(|ask| ask.named().to_string())
                .collect()
        })
        .unwrap_or_default()
}

/// The operation an ask sent to a curator is journalled under.
pub(crate) const OPERATION: &str = "asking a curator for a member";

/// The curator answering for `medium` in the stack as it stands.
pub(crate) async fn collector(ctx: &Ctx, medium: Medium) -> Option<Collector> {
    named_collector(ctx, medium)
        .await
        .map(|(_, collector)| collector)
}

/// The curator answering for `medium` in the stack as it stands, with the id of the
/// service it fronts.
pub(crate) async fn named_collector(ctx: &Ctx, medium: Medium) -> Option<(String, Collector)> {
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok()?;
    let fillers = crate::app::targets::fillers_here(ctx, &manifest);
    crate::app::targets::collector(ctx, &fillers, medium).await
}

/// Journal that the curator `service` was asked for the `unit` `reference` names, kept as
/// `kept`, holding none of it before where `whole`.
///
/// # Errors
///
/// The refusal for a journal that could not be written: the ask stands, unrecorded.
pub(crate) fn journalled(
    ctx: &Ctx,
    service: &str,
    unit: Unit,
    reference: &str,
    kept: Reference,
    whole: bool,
) -> Result<(), Box<Problem>> {
    let change = crate::journal::Change {
        at: ctx.stamp(),
        operation: OPERATION.to_owned(),
        target: service.to_owned(),
        kind: crate::journal::Kind::Asked {
            unit,
            reference: reference.to_owned(),
            kept: kept.to_string(),
            whole,
        },
    };
    let written = crate::app::targets::layout(ctx).map_or(Err(Failure::Nowhere), |paths| {
        crate::app::recover::journalled(&paths.journal(), std::slice::from_ref(&change))
    });
    written.map_err(|failure| {
        Box::new(crate::app::recover::unrecorded(
            &format!("Asking for {kept}"),
            &failure,
        ))
    })
}

/// Where the curator `target` holds the files of the `unit` `reference` names, as it sees
/// them, or nothing where it is not the curator in place or does not say.
pub(crate) async fn held_at(
    ctx: &Ctx,
    target: &str,
    unit: Unit,
    reference: &str,
) -> Option<Vec<String>> {
    let (_, curator) = named_collector(ctx, unit.medium())
        .await
        .filter(|(service, _)| service == target)?;
    curator.files(unit, reference).await.ok()
}

/// Take the ask `undo` names back from the curator it was sent to, and off the household
/// list, as undoing it asks.
///
/// # Errors
///
/// What stood in the way, in the words a reversal reports it in.
pub(crate) async fn unasked(
    ctx: &Ctx,
    target: &str,
    (unit, reference, kept): (Unit, &str, &str),
) -> Result<(), String> {
    let gone = || format!("the ask {kept} at {target}");
    let named: Reference = kept.parse().map_err(|_| gone())?;
    let path = kept_at(ctx).map_err(|_| gone())?;
    let (_, curator) = named_collector(ctx, unit.medium())
        .await
        .filter(|(service, _)| service == target)
        .ok_or_else(gone)?;
    curator.remove(unit, reference).await.map_err(|_| gone())?;
    store::withdrawn(&path, named, ctx.stamp())
        .map(|_| ())
        .map_err(|_| gone())
}

/// Let the waiting ask `medium`-`number` through, asking its curator for it, or turn it
/// down with `reason`; and say what came of it, in the line an operator reads it back in.
///
/// Under a rehearsal, what would come of it, with nothing asked or written.
///
/// # Errors
///
/// A [`Problem`] where no ask by that reference is waiting, where the disk has no room
/// for one let through, where the curator cannot be asked or would not take it, and
/// where the asks or the reasons cannot be written.
pub(crate) async fn decided(
    ctx: &Ctx,
    medium: Medium,
    number: u64,
    reason: Option<&str>,
) -> Result<String, Box<Problem>> {
    let named = Reference::Kept(medium, number);
    let path = kept_at(ctx)?;
    let kept = store::kept(&path).map_err(|why| Box::new(why.problem()))?;
    let waiting = kept
        .asks
        .into_iter()
        .find(|ask| ask.named() == named && ask.standing == Standing::Waiting)
        .ok_or_else(|| Box::new(crate::asking::nothing_to_decide(named)))?;
    if reason.is_none() {
        crate::space::run::admits(ctx).await?;
    }
    let said = said_of(&waiting.name, reason);
    if ctx.dry_run {
        return Ok(format!(
            "{said} — rehearsed, and nothing was sent or decided"
        ));
    }
    let at = ctx.stamp();
    let mut whole = None;
    let standing = match reason {
        None => {
            let (service, curator) = named_collector(ctx, medium)
                .await
                .ok_or_else(|| Box::new(unreached(NOTHING_DECIDED)))?;
            let held = curator
                .candidate(waiting.unit, &waiting.reference)
                .await
                .ok()
                .flatten()
                .map(|found| found.state);
            sent(&curator, waiting.unit, &waiting.reference).await?;
            whole = Some((service, held == Some(CandidateState::MayAsk)));
            Standing::Sent
        }
        Some(reason) => {
            let mut reasons = crate::app::refusals::load(ctx);
            reasons.keep(named, reason, Some(at));
            crate::app::refusals::keep(ctx, &reasons)?;
            Standing::Declined
        }
    };
    store::settled(&path, named, standing, at).map_err(|why| Box::new(why.problem()))?;
    if let Some((service, whole)) = whole {
        journalled(
            ctx,
            &service,
            waiting.unit,
            &waiting.reference,
            named,
            whole,
        )?;
    }
    Ok(said)
}

/// Close every ask the core keeps that has waited `after` days or more with nobody ruling
/// on it, keeping `reason` as why, and say how many; under a rehearsal, how many it would.
///
/// An ask whose date cannot be read is never closed: it has not been shown to have waited.
///
/// # Errors
///
/// What stopped the asks or the reasons being read or written, as the line a run reads.
pub(crate) fn expired(ctx: &Ctx, after: u32, reason: &str) -> Result<usize, String> {
    let Some(path) = crate::app::targets::beside_env(ctx, ASKS) else {
        return Ok(0);
    };
    let now = ctx.stamp();
    let overdue: Vec<Reference> = store::kept(&path)
        .map_err(|why| why.to_string())?
        .asks
        .iter()
        .filter(|ask| ask.standing == Standing::Waiting && overstayed(ask.asked_at, after, now))
        .map(Ask::named)
        .collect();
    closing(ctx, (&overdue, now), reason, &mut |named| {
        store::settled(&path, named, Standing::Expired, now).map(|_| ())
    })
}

/// Whether something asked for at `asked_at` has waited `after` days or more by `now`.
pub(crate) fn overstayed(asked_at: Instant, after: u32, now: Instant) -> bool {
    crate::asking::waiting_for(Some(asked_at), now).is_some_and(|days| days >= u64::from(after))
}

/// Close each ask `overdue` names through `settle`, keeping `reason` as why at `now`, and
/// say how many; under a rehearsal, how many it would, with nothing written.
///
/// # Errors
///
/// What stopped an ask or the reasons being written, as the line a run reads.
pub(crate) fn closing(
    ctx: &Ctx,
    (overdue, now): (&[Reference], Instant),
    reason: &str,
    settle: &mut dyn FnMut(Reference) -> Result<(), Failure>,
) -> Result<usize, String> {
    if ctx.dry_run || overdue.is_empty() {
        return Ok(overdue.len());
    }
    let mut reasons = crate::app::refusals::load(ctx);
    for named in overdue {
        settle(*named).map_err(|why| why.to_string())?;
        reasons.closed(*named, reason, Some(now));
    }
    crate::app::refusals::keep(ctx, &reasons).map_err(|why| why.with_why())?;
    Ok(overdue.len())
}

/// What the member `member` may still ask for of `medium`: the limit and period `films`,
/// what the household holds them to for a film, give, each ask they made of `medium`
/// inside that period counted once, and none that was turned down or closed.
pub(crate) fn left(kept: &[Ask], films: Left, member: &str, medium: Medium, now: Instant) -> Left {
    let used = films.days.map_or(0, |days| {
        kept.iter()
            .filter(|ask| ask.member == member && ask.unit.medium() == medium)
            .filter(|ask| {
                matches!(
                    ask.standing,
                    Standing::Waiting | Standing::Sent | Standing::PartlyHere | Standing::Here
                )
            })
            .filter(|ask| {
                crate::asking::waiting_for(Some(ask.asked_at), now)
                    .is_some_and(|age| age < u64::from(days))
            })
            .count()
    });
    Left {
        limit: films.limit,
        used: u32::try_from(used).unwrap_or(u32::MAX),
        days: films.days,
    }
}

/// Read each sent ask back from its curator, and mark those the house now holds, all of
/// them or in part, with when the core first saw them held. Nothing under a rehearsal, and
/// an ask whose curator does not answer stays where it stood.
pub(crate) async fn arrivals(ctx: &Ctx) {
    let Some(path) = crate::app::targets::beside_env(ctx, ASKS) else {
        return;
    };
    if ctx.dry_run {
        return;
    }
    let waiting: Vec<Ask> = every(ctx)
        .into_iter()
        .filter(|ask| matches!(ask.standing, Standing::Sent | Standing::PartlyHere))
        .collect();
    for medium in Medium::ALL {
        let of_medium: Vec<&Ask> = waiting
            .iter()
            .filter(|ask| ask.unit.medium() == medium)
            .collect();
        if of_medium.is_empty() {
            continue;
        }
        let Some(curator) = collector(ctx, medium).await else {
            continue;
        };
        for ask in of_medium {
            let held = match curator.candidate(ask.unit, &ask.reference).await {
                Ok(Some(found)) if found.state == CandidateState::Here => Standing::Here,
                Ok(Some(found)) if found.state == CandidateState::PartlyHere => {
                    Standing::PartlyHere
                }
                _ => continue,
            };
            let at = ctx.stamp();
            if let Ok(Some(member)) = store::arrived(&path, ask.named(), held, at) {
                crate::notify::fanning::ready(ctx, &member);
                crate::push::telling::ready(ctx, &member);
                let named = ask.named().to_string();
                ctx.narrator
                    .arrived(&crate::ports::Arrival {
                        member: &member,
                        ask: &named,
                        title: &ask.name,
                    })
                    .await;
            }
        }
    }
}

/// Ask `curator` for the candidate `reference` names, as a `unit`.
///
/// # Errors
///
/// The refusal for a curator that would not answer or would not take it.
pub(crate) async fn sent(
    curator: &Collector,
    unit: Unit,
    reference: &str,
) -> Result<(), Box<Problem>> {
    curator
        .request(unit, reference)
        .await
        .map(|_| ())
        .map_err(|_| Box::new(unreached(NOTHING_DECIDED)))
}

/// `ask` as a line of the household list, with the reason it was turned down where
/// `reasons` holds one.
pub(crate) fn listed(ask: &Ask, reasons: &crate::asking::Reasons, now: Instant) -> MemberRequest {
    let state = match ask.standing {
        Standing::Waiting => State::WaitingForApproval,
        Standing::Sent => State::Getting,
        Standing::PartlyHere => State::PartlyHere,
        Standing::Here => State::Here,
        Standing::Declined | Standing::Expired | Standing::Withdrawn => State::Declined,
    };
    MemberRequest {
        id: ask.named().to_string(),
        asked: Some(ask.asked_at),
        title: Some(ask.name.clone()),
        year: ask.year,
        arrived: ask.arrived_at,
        shelf_id: None,
        media: Some(ask.unit.noun().to_owned()),
        kind: Some(TitleKind::from(ask.unit.medium())),
        unit: Some(TitleUnit::from(ask.unit)),
        state: Some(state),
        waiting_days: (state == State::WaitingForApproval)
            .then(|| crate::asking::waiting_for(Some(ask.asked_at), now))
            .flatten(),
        estimate: None,
        refused: reasons.of(ask.named()).cloned(),
        also_asked: Vec::new(),
    }
}

/// Said where the curator of music or books could not be asked or would not answer.
fn unreached(doing: &str) -> Problem {
    Problem::new(
        UNREACHABLE,
        format!("the curator of music or books would not answer, so {doing}"),
        "An ask the core keeps goes to the curator once it is let through, and the curator \
         did not take it, so nothing was changed: the ask still waits where it waited",
        Remedy::new("Check the curator is running, then run this again"),
    )
}

/// What a decision on an ask the core keeps for `what` comes to, as the line an operator
/// reads it back in.
pub(crate) fn said_of(what: &str, reason: Option<&str>) -> String {
    match reason {
        None => format!("{what} was approved and is being fetched"),
        Some(reason) => format!(
            "{what} was turned down: {reason} — kept here, and read on the household list \
             by whoever asked"
        ),
    }
}

#[cfg(test)]
mod tests;
