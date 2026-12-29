//! The request service asked to follow what arrives, and what it answers as the report's lines.

use super::tokens::{route_of, through_the_gate};
use super::Ctx;
use crate::app::targets::{request_service, requests_as_owner};
use crate::ports::service::{Arrivals, Failure, RegisteredTarget, Requests};
use crate::seed::{State, Wiring};
use crate::wiring::Fillers;

/// Why a rehearsal cannot say what the request service would switch on.
const UNASKED: &str = "only the request service knows which libraries it has not seen yet, and \
                       asking it switches them on";

/// What the filler of `request.intake` answers when asked to follow what arrives; nothing
/// where there is none, it cannot be asked, or it is not set up.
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

/// What `requests` follows, once it is told that what else it switched on is said.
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

/// Whether `target` stands at the request gate's route for its kind.
fn is_ours(target: &RegisteredTarget) -> bool {
    target.at == through_the_gate(route_of(target.kind))
}

/// The report's lines on `arrivals` at the request service called `name`.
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
