//! The request gate's routes, handed to it again once what is installed has moved.
//!
//! The gate forwards to the majors of the media server the stack runs, and to no other, so an
//! update of the media server across a major is refused by the gate until it is handed its
//! routes again.

use super::super::Ctx;
use super::{asked, seed_gate_routes};
use crate::app::engine::Containers;
use crate::app::gating;
use crate::app::targets::MediaServer;
use crate::seed::State;
use lemonfiber_contract::capabilities::request::gate;

/// Hold the gate that holds routes to those it should hold over what is installed now, as a
/// seed pass does it: what each line of the pass came to, the gate's own first. Nothing where
/// the stack or the record of what is installed cannot be read, where no gate runs, or where
/// it was handed no route yet.
pub(in crate::seed::run) async fn regate(ctx: &Ctx) -> Option<Vec<State>> {
    let (services, _, fillers) = super::super::managed(ctx)?;
    let (filler, _) = fillers.filling(gate::CAPABILITY)?;
    if !gating::runs(&services, &fillers)
        || !Containers::read(ctx).await.living().contains(&filler.id)
    {
        return None;
    }
    match asked(ctx, &fillers).await {
        Ok((_, admitted)) if admitted.is_empty() => return None,
        Ok(_) => {}
        Err(state) => return Some(vec![state]),
    }
    let server = MediaServer::of(&fillers);
    let wirings = Box::pin(seed_gate_routes(ctx, &services, &fillers, server.as_ref())).await;
    if wirings.is_empty() {
        return Some(server.iter().map(unasked).collect());
    }
    Some(wirings.into_iter().map(|wiring| wiring.state).collect())
}

/// The gate keeps the routes it holds, since `server` cannot be asked as its administrator.
fn unasked(server: &MediaServer) -> State {
    State::Skipped {
        reason: format!(
            "{} cannot be asked as its administrator, so the request gate keeps the routes it \
             holds and may refuse what is asked of {} through it",
            server.name(),
            server.name()
        ),
    }
}
