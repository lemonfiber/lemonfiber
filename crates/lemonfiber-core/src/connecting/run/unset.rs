//! The request service between being emptied and being set up again.
//!
//! Emptied, it answers whoever opens its page first, so it is not left running: it is written
//! down that it owes being set up, it is held back from every other start, it is started just
//! before the stack is wired to it, and stopped again where that did not set it up.

use super::starting_over::{installed, read_anew, stack, DOING};
use crate::app::targets::connected::StartingOver;
use crate::app::{engine, record, targets, Ctx};
use crate::config::paths::UNSET;
use crate::error::Problem;
use crate::seed::{State, Wiring};
use serde::{Deserialize, Serialize};

/// A request service that was emptied and is not set up yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Unset {
    /// The service.
    pub(crate) over: StartingOver,
    /// Whether it was started to be set up.
    #[serde(default)]
    pub(crate) started: bool,
}

/// The request service that is emptied and not set up yet, where one is.
///
/// # Errors
///
/// Where the record of it cannot be read.
pub(crate) fn unset(ctx: &Ctx) -> Result<Option<Unset>, Box<Problem>> {
    record::read(targets::beside_env(ctx, UNSET).as_deref())
}

/// Write down that `over` is emptied and owes being set up.
///
/// # Errors
///
/// Why it could not be written down.
pub(super) fn owed(ctx: &Ctx, over: &StartingOver) -> Result<(), Box<Problem>> {
    kept(
        ctx,
        Some(&Unset {
            over: over.clone(),
            started: false,
        }),
    )
}

/// Write down that nothing owes being set up, since the request service holds what it held.
///
/// # Errors
///
/// Why it could not be written down.
pub(super) fn whole(ctx: &Ctx) -> Result<(), Box<Problem>> {
    if unset(ctx)?.is_some() {
        kept(ctx, None)?;
    }
    Ok(())
}

/// Keep `unset` as what is written down.
fn kept(ctx: &Ctx, unset: Option<&Unset>) -> Result<(), Box<Problem>> {
    record::keep(targets::beside_env(ctx, UNSET).as_deref(), &unset.cloned())
}

/// Start the request service that owes being set up, just before the stack is wired to it: why
/// not, where it could not be.
pub(crate) async fn opened(ctx: &Ctx) -> Option<Wiring> {
    let unset = unset(ctx).ok().flatten().filter(|_| !ctx.dry_run)?;
    if unset.started {
        return None;
    }
    let started = started(ctx, &unset.over).await;
    started
        .err()
        .map(|why| Wiring::settled(connection(&unset.over), State::Failed { detail: why }))
}

/// Start `over` on its emptied directory, written down first so nothing holds it back.
async fn started(ctx: &Ctx, over: &StartingOver) -> Result<(), String> {
    let said = |why: Box<Problem>| why.summary;
    let stack = stack(ctx).map_err(said)?;
    let claim = engine::claimed(ctx, DOING).await.map_err(said)?;
    let ran = match read_anew(ctx, &stack, over).await {
        Ok(()) => {
            let noted = kept(
                ctx,
                Some(&Unset {
                    over: over.clone(),
                    started: true,
                }),
            );
            match noted {
                Ok(()) => engine::ran(ctx, &stack, &over.service, true).await,
                Err(why) => Err(said(why)),
            }
        }
        Err(why) => Err(why),
    };
    engine::released(claim).await;
    ran
}

/// End what [`opened`] began: forgotten once the request service is set up, and stopped again,
/// still written down, where it is not. What is said of it there.
pub(crate) async fn closed(ctx: &Ctx) -> Option<Wiring> {
    let unset = unset(ctx).ok().flatten().filter(|_| !ctx.dry_run)?;
    if unset.started && set_up(ctx).await {
        let forgotten = kept(ctx, None).err()?;
        let detail = forgotten.summary;
        return Some(Wiring::settled(
            connection(&unset.over),
            State::Failed { detail },
        ));
    }
    if matches!(installed(ctx, &unset.over), Ok(None)) {
        let _ = kept(ctx, None);
        return None;
    }
    let stopped = stopped(ctx, &unset.over).await;
    let detail = match stopped {
        Ok(()) => format!(
            "{} is stopped until lemonfiber can set it up, since nobody else may do that before; \
             lemonfiber seed tries again",
            unset.over.name
        ),
        Err(why) => format!(
            "{} is not set up, answers whoever opens its page first, and could not be stopped: \
             {why}. Stop it, then run lemonfiber seed",
            unset.over.name
        ),
    };
    Some(Wiring::settled(
        connection(&unset.over),
        State::Failed { detail },
    ))
}

/// Whether the request service says that it is set up.
async fn set_up(ctx: &Ctx) -> bool {
    let Ok(manifest) = ctx.stack.checked_manifest(ctx.today()) else {
        return false;
    };
    let fillers = targets::fillers_here(ctx, &manifest);
    let Some(filler) = targets::request_service(&fillers) else {
        return false;
    };
    match targets::requests_as_owner(ctx, filler).await {
        Some(requests) => requests.initialized().await.unwrap_or(false),
        None => false,
    }
}

/// Stop `over`, and hold it back from every start but the one that sets it up.
async fn stopped(ctx: &Ctx, over: &StartingOver) -> Result<(), String> {
    let said = |why: Box<Problem>| why.summary;
    let stack = stack(ctx).map_err(said)?;
    let claim = engine::claimed(ctx, DOING).await.map_err(said)?;
    let ran = engine::ran(ctx, &stack, &over.service, false).await;
    engine::released(claim).await;
    owed(ctx, over).map_err(said)?;
    ran
}

/// What the report calls this.
fn connection(over: &StartingOver) -> String {
    format!("{} set up again after it started over", over.name)
}
