//! What a plugin's services behind a fence are connected to the core with, once they may reach
//! it.

use super::{managed, recounting, rendering};
use crate::app::plugins::granting::reaching;
use crate::app::Ctx;
use crate::seed::{State, Wiring};

/// Make each connection of `plugin` to the core, as a pass makes it: the renderer it brings
/// provisioned, and each of its services that tells the core what happened asked to. Nothing
/// where it brings neither, and a connection that failed where what is installed cannot be read.
pub(crate) async fn told_the_core(ctx: &Ctx, plugin: &str) -> Vec<Wiring> {
    let reaching = match reaching::every_here(ctx) {
        Ok(reaching) => reaching,
        Err(problem) => return vec![unopened(problem.summary)],
    };
    let Some((_, _, fillers)) = managed(ctx) else {
        return vec![unopened(UNREAD.to_owned())];
    };
    let brought = |one: &crate::wiring::Filler| one.brought_by() == Some(plugin);
    let renders = fillers
        .filling(lemonfiber_contract::capabilities::metrics::render::CAPABILITY)
        .is_some_and(|(filler, _)| brought(filler));
    let mut wirings = Vec::new();
    if renders {
        wirings.extend(rendering::seed_renderer(ctx, &fillers, &reaching, true).await);
    }
    let told = |service: &str| recounting::told_at(ctx, &reaching, service);
    wirings.extend(recounting::seed_events(ctx, &fillers, &told, &brought).await);
    crate::app::engine::first::withheld::wirings(ctx, wirings)
}

/// What the report calls the services behind a fence reaching the core.
const FENCED: &str = "What reaches lemonfiber from behind a fence";

/// Why nothing was connected where what is installed cannot be read.
const UNREAD: &str = "what is installed could not be read, so nothing was connected";

/// The services behind a fence reaching the core, failed for `detail`.
pub(super) fn unopened(detail: String) -> Wiring {
    Wiring::settled(FENCED.to_owned(), State::Failed { detail })
}
