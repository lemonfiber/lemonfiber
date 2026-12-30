//! What a plugin's services behind a fence are connected to the core with, once they may reach
//! it.

use super::{read_managed, recounting, rendering};
use crate::app::plugins::granting::reaching;
use crate::app::{engine, Ctx};
use crate::error::Problem;
use crate::seed::{State, Wiring};
use crate::wiring::Fillers;

/// What connecting services to the core is called where it holds the stack.
const CONNECTING: &str = "seed";

/// Make every connection to the core, holding the stack from before the record of what may reach
/// it is read until each key is handed out, so none is made for an approval that ended meanwhile.
/// Where another act holds the stack longer than this waits, that is one connection that failed.
///
/// # Errors
///
/// Where what is installed cannot be read.
pub(super) async fn seeded(ctx: &Ctx, fillers: &Fillers) -> Result<Vec<Wiring>, Box<Problem>> {
    let claim = match engine::claimed(ctx, CONNECTING).await {
        Ok(claim) => claim,
        Err(held) => return Ok(vec![unopened(held.summary)]),
    };
    let made = Box::pin(all(ctx, fillers)).await;
    engine::released(claim).await;
    made
}

/// [`seeded`], with the stack held.
async fn all(ctx: &Ctx, fillers: &Fillers) -> Result<Vec<Wiring>, Box<Problem>> {
    let reaching = reaching::every_here(ctx)?;
    let older = reaching::standing::brought_up_to_date(ctx, &reaching).await;
    let mut wirings: Vec<Wiring> = older.map(unopened).into_iter().collect();
    wirings.extend(rendering::seed_renderer(ctx, fillers, &reaching, false).await);
    wirings.extend(recounting::seed_events_here(ctx, fillers, &reaching, &|_| true).await);
    Ok(wirings)
}

/// Make each connection of `plugin` to the core, as a pass makes it: the renderer it brings
/// provisioned, and each of its services that tells the core what happened asked to. Nothing
/// where it brings neither, and a connection that failed where what is installed cannot be read.
pub(crate) async fn told_the_core(ctx: &Ctx, plugin: &str) -> Vec<Wiring> {
    let read = reaching::every_here(ctx)
        .and_then(|reaching| read_managed(ctx).map(|(_, _, fillers)| (reaching, fillers)));
    let (reaching, fillers) = match read {
        Ok(read) => read,
        Err(problem) => return vec![unopened(problem.summary)],
    };
    let brought = |one: &crate::wiring::Filler| one.brought_by() == Some(plugin);
    let renders = fillers
        .filling(lemonfiber_contract::capabilities::metrics::render::CAPABILITY)
        .is_some_and(|(filler, _)| brought(filler));
    let mut wirings = Vec::new();
    if renders {
        wirings.extend(rendering::seed_renderer(ctx, &fillers, &reaching, true).await);
    }
    wirings.extend(recounting::seed_events_here(ctx, &fillers, &reaching, &brought).await);
    crate::app::engine::first::withheld::wirings(ctx, wirings)
}

/// What the report calls the services behind a fence reaching the core.
const FENCED: &str = "What reaches lemonfiber from behind a fence";

/// The services behind a fence reaching the core, failed for `detail`.
fn unopened(detail: String) -> Wiring {
    Wiring::settled(FENCED.to_owned(), State::Failed { detail })
}
