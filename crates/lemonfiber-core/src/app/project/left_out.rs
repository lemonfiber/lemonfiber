//! What a start refused or left out since the files of a service could not be carried over,
//! written down, so that status and the doctor say it for as long as it holds: nobody reads
//! the answer of a start at boot.

use crate::app::Ctx;
use crate::error::{Diagnose as _, Problem};
use crate::model::{LeftOut, Waiting};

/// What the record is called.
const FILE: &str = "left-out.json";

/// Write down that a start of `reached` left `now` out, in place of what an earlier one left
/// out of those.
///
/// # Errors
///
/// Where the record cannot be read or written.
pub(super) fn noted(ctx: &Ctx, reached: &[String], now: &[LeftOut]) -> Result<(), Box<Problem>> {
    let at = crate::app::targets::beside_env(ctx, FILE);
    let before: Vec<LeftOut> = crate::app::record::read(at.as_deref())?;
    let is_judged = |one: &LeftOut| {
        reached.contains(&one.service) || now.iter().any(|it| it.service == one.service)
    };
    let mut held: Vec<LeftOut> = before
        .iter()
        .filter(|one| !is_judged(one))
        .cloned()
        .collect();
    held.extend(now.iter().cloned());
    if held == before {
        return Ok(());
    }
    crate::app::record::keep(at.as_deref(), &held)
}

/// Each service on record for which it still holds: one not started has no container since, and
/// one that stayed as it was has the container of another entry than the project gives it. None
/// the project declares no more, and none of `waiting`, which no start can help before the
/// operator has.
///
/// # Errors
///
/// Where the record cannot be read, or the engine does not say which containers it holds.
pub(crate) async fn standing(ctx: &Ctx, waiting: &[Waiting]) -> Result<Vec<LeftOut>, Box<Problem>> {
    let at = crate::app::targets::beside_env(ctx, FILE);
    let mut held: Vec<LeftOut> = crate::app::record::read(at.as_deref())?;
    if held.is_empty() {
        return Ok(held);
    }
    let listed = ctx.seams.engine.list(&ctx.settings.project).await;
    let containers = listed.map_err(|failure| Box::new(failure.problem()))?;
    let digests = super::converging::digests(ctx);
    held.retain(|one| {
        let Some(digest) = digests.get(&one.service) else {
            return false;
        };
        if waiting.iter().any(|it| it.service == one.service) {
            return false;
        }
        let container = containers
            .iter()
            .find(|it| it.service == one.service && !it.one_off);
        match container {
            None => !one.runs_on,
            Some(container) => one.runs_on && container.entry.as_ref() != Some(digest),
        }
    });
    Ok(held)
}

#[cfg(test)]
mod tests;
