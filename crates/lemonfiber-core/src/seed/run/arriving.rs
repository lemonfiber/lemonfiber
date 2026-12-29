//! The request service asked, on every pass, to learn what has arrived: from the media
//! server's libraries of films and series, and from the curators lemonfiber handed it.
//!
//! Lemonfiber's own among the curators it holds are those at the request gate's route for
//! the kind they fetch, since it hands one over nowhere else. What the service switched on,
//! what it left off and why, and anything else it switched on are each said; the last is
//! named by the service again until it is told that it was said.

use super::tokens::{route_of, through_the_gate};
use super::Ctx;
use crate::app::targets::{request_service, requests_as_owner};
use crate::ports::service::{Arrivals, Failure, RegisteredTarget, Requests};
use crate::seed::{State, Wiring};
use crate::wiring::Fillers;

/// Why a rehearsal cannot say what the request service would switch on.
const UNASKED: &str = "only the request service knows which libraries it has not seen yet, and \
                       asking it switches them on";

/// Have whatever fills `request.intake` follow what arrives, once it is set up. Nothing
/// where nothing fills it, it cannot be asked, or its setup has not finished.
pub(super) async fn seed_arrivals(ctx: &Ctx, fillers: &Fillers) -> Vec<Wiring> {
    let Some(asked) = request_service(fillers) else {
        return Vec::new();
    };
    let name = &fillers.fronted_by(asked).unwrap_or(asked).name;
    let Some(requests) = requests_as_owner(ctx, asked).await else {
        return Vec::new();
    };
    if !matches!(requests.initialized().await, Ok(true)) {
        return Vec::new();
    }
    if ctx.dry_run {
        return vec![followed(
            name,
            State::Skipped {
                reason: UNASKED.to_owned(),
            },
        )];
    }
    match follow(requests.as_ref()).await {
        Ok(arrivals) => said(name, arrivals),
        Err(failure) => vec![followed(name, crate::seed::unreached(&failure))],
    }
}

/// Ask `requests` to follow what arrives, and tell it that what else it switched on is
/// said. Where that second call fails, the service names it again on the next pass.
async fn follow(requests: &dyn Requests) -> Result<Arrivals, Failure> {
    let mut ours = requests.fulfilment_targets().await?;
    ours.retain(is_ours);
    let mut arrivals = requests.follow_arrivals(&ours, &[]).await?;
    if arrivals.besides.is_empty() {
        return Ok(arrivals);
    }
    if let Ok(since) = requests.follow_arrivals(&ours, &arrivals.besides).await {
        arrivals.on.extend(since.on);
    }
    Ok(arrivals)
}

/// Whether lemonfiber handed `target` over: it stands at the gate's route for its kind.
fn is_ours(target: &RegisteredTarget) -> bool {
    target.at == through_the_gate(route_of(target.kind))
}

/// What `arrivals` says of the request service called `name`, a line for each; one line
/// where nothing changed and nothing is left off.
fn said(name: &str, arrivals: Arrivals) -> Vec<Wiring> {
    let on = arrivals
        .on
        .into_iter()
        .map(|one| Wiring::settled(seen(name, &one), State::Wired));
    let left = arrivals
        .left
        .into_iter()
        .map(|one| Wiring::settled(seen(name, &one.name), State::LeftOff { reason: one.why }));
    let besides = arrivals
        .besides
        .into_iter()
        .map(|one| Wiring::settled(format!("Switched on at {name}: {one}"), State::Wired));
    let mut wirings: Vec<Wiring> = on.chain(left).chain(besides).collect();
    if wirings.is_empty() {
        wirings.push(followed(name, State::AlreadyWired));
    }
    wirings
}

/// What the report calls one library or curator the request service called `name` follows.
fn seen(name: &str, followed: &str) -> String {
    format!("What arrives in {followed}, seen by {name}")
}

/// Everything the request service called `name` follows, resting in `state`.
fn followed(name: &str, state: State) -> Wiring {
    Wiring::settled(format!("What arrives, seen by {name}"), state)
}

#[cfg(test)]
mod tests;
