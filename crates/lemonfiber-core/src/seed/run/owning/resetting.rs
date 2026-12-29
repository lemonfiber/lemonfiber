//! Claiming back, as a reset does, every part lemonfiber claimed that is open again. A
//! part lemonfiber's record holds whose holder cannot be checked is said so, left as it
//! is, and keeps its record; one found lemonfiber's again is recorded so.

use super::{
    answered, claimed, claimed_with, closed, closed_unclaimed, connection, not_known, opted, ours,
    parts, record_not_ours, record_ours, unasked, unchecked, Coded, Left, Reaching, Restarted,
    FIELD, NOBODY,
};
use crate::app::Ctx;
use crate::baseline::Baseline;
use crate::instant::Instant;
use crate::model::ResetStop;
use crate::plugin::Installed;
use crate::ports::service::Owner;
use crate::seed::run::restarting::Restarting;
use crate::seed::{State, Wiring};
use crate::wiring::Fillers;

/// Claim back every part lemonfiber claimed that is open again, among the stack's
/// services and `installed`'s — what a reset owes it — or, until `confirm`, say that it
/// would, and each upstream a claim started again that left a sibling as it is; and each
/// service a stop of a part it could not claim left running, and each part it stops, or
/// until `confirm` would. `records`
/// keeps each part found held by somebody lemonfiber is not as not held by lemonfiber.
pub(in crate::seed::run) async fn put_back(
    ctx: &Ctx,
    (fillers, installed): (&Fillers, &[Installed]),
    (baseline, records, at): (&Baseline, &mut Baseline, Instant),
    confirm: bool,
) -> crate::seed::run::PutBack {
    let left = Left::default();
    let mut wirings = Vec::new();
    let mut stops = Vec::new();
    for (claimable, asked) in parts(ctx, fillers).await {
        let (id, name) = (claimable.part.id.as_str(), claimable.part.name.as_str());
        if baseline.expected(id, FIELD).is_none() {
            continue;
        }
        let installed_at = claimable.speaker.installed_at;
        let held = ours(baseline, id, installed_at);
        let Some(asked) = asked else {
            let wiring = Wiring::settled(connection(name), unasked(name));
            if held {
                wirings.push(unchecked(name, wiring));
                continue;
            }
            stops.push(stop(ctx, id, false));
            let why = not_known(name);
            let state = closed_unclaimed((ctx, &left), (id, confirm), why, wiring.state).await;
            record_not_ours(records, id, at);
            wirings.push(Wiring::settled(connection(name), state));
            continue;
        };
        let restarted = Restarted {
            ctx,
            restarting: Restarting::of(fillers, claimable.speaker, asked.0.clone()),
            stops: confirm,
            left: &left,
        };
        let reaching = Reaching {
            part: &asked,
            restarts: &restarted,
        };
        let owner = super::held(&asked).await;
        let open = matches!(owner, Ok(Owner::Open));
        if open || (!held && super::claiming::unheld(&owner).is_some()) {
            stops.push(stop(ctx, restarted.restarting.upstream(), open));
        }
        let state = match owner {
            Ok(Owner::Ours) => {
                record_ours(records, (id, installed_at), at);
                continue;
            }
            Ok(Owner::Open) if confirm => {
                if let Some(coded) = Coded::of(installed, claimable.speaker) {
                    let wiring = claimed_with(ctx, claimable, reaching, &coded).await;
                    kept(records, (id, installed_at, at), &wiring.state);
                    wirings.push(opted(claimable, wiring, &asked).await);
                    continue;
                }
                answered(claimable, claimed(reaching).await)
            }
            Ok(Owner::Open) => State::WouldWire {
                yours: Some(NOBODY.to_owned()),
                ours: None,
            },
            Ok(Owner::Theirs) => answered(claimable, Ok(Owner::Theirs)),
            other if held => {
                let wiring = Wiring::settled(connection(name), answered(claimable, other));
                wirings.push(unchecked(name, wiring));
                continue;
            }
            other => answered(claimable, closed(reaching, other).await),
        };
        kept(records, (id, installed_at, at), &state);
        let wiring = Wiring::settled(connection(name), state);
        wirings.push(opted(claimable, wiring, &asked).await);
    }
    let shut = left.into_inner().unwrap_or_default();
    wirings.extend(shut.held);
    (wirings, shut.left, stops)
}

/// The stop of `part` a reset makes, only where claiming it back does not hold where it is
/// claimed first, with each service stopped with it.
fn stop(ctx: &Ctx, part: &str, unless_claimed: bool) -> ResetStop {
    ResetStop {
        part: part.to_owned(),
        services: crate::app::engine::first::accompanying(ctx, &[part.to_owned()]),
        unless_claimed,
    }
}

/// `records` keeping the part `id` as lemonfiber's at `at`, under the install of its plugin
/// made at `installed_at`, where `state` says a reset
/// claimed it back, and as not lemonfiber's where it says it could not.
fn kept(
    records: &mut Baseline,
    (id, installed_at, at): (&str, Option<Instant>, Instant),
    state: &State,
) {
    match state {
        State::Wired | State::AlreadyWired => record_ours(records, (id, installed_at), at),
        State::WouldWire { .. } => {}
        _ => record_not_ours(records, id, at),
    }
}
