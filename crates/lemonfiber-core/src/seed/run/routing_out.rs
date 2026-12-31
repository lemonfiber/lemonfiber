//! The request service, where it declares egress, handed its way out of the machine on
//! every apply: the proxy its egress answers at, the hosts that egress carries it to, and
//! the services it reaches without it, written only where what it holds differs, journalled
//! first and taken up once it starts again.

use std::collections::BTreeMap;

use lemonfiber_contract::capabilities::request::intake;

use super::restarting::{journalled, Restarting};
use super::Ctx;
use crate::app::targets::{spoken, Spoken};
use crate::journal::Kind;
use crate::ports::service::{Applied, RouteOut, RoutingOut as _};
use crate::seed::{State, Wiring};
use crate::wiring::Fillers;

/// What the report calls this connection.
pub(super) const CONNECTION: &str = "The request service's way out of the machine";

/// Hand the filler of `request.intake` the way out of the machine the stack written to
/// disk comes to, where it fronts a service declaring egress and speaks the contract.
pub(super) async fn seed_route_out(ctx: &Ctx, fillers: &Fillers) -> Option<Wiring> {
    fillers.filling(intake::CAPABILITY)?;
    routed_out(ctx, fillers, &routes_out(ctx)?).await
}

/// The way out of the machine each service an egress is written beside is handed, as the
/// stack written to disk comes to it; nothing where the stack or the register of what is
/// installed cannot be read.
fn routes_out(ctx: &Ctx) -> Option<BTreeMap<String, RouteOut>> {
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok()?;
    let register = crate::app::plugins::read(ctx).ok()?;
    Some(crate::app::project::current(ctx, &manifest, register.installed()).routes_out)
}

/// Hand the filler of `request.intake` among `fillers` the route `routes` holds for the
/// service it fronts; nothing where `routes` holds none, or it does not speak the contract
/// or does not answer over it.
async fn routed_out(
    ctx: &Ctx,
    fillers: &Fillers,
    routes: &BTreeMap<String, RouteOut>,
) -> Option<Wiring> {
    let (asker, _) = fillers.filling(intake::CAPABILITY)?;
    let upstream = fillers.fronted_by(asker).unwrap_or(asker);
    let wanted = routes.get(&upstream.id)?;
    let Spoken::Over(adapter) = spoken(ctx, asker, intake::CAPABILITY, intake::MAJOR).await else {
        return None;
    };
    let state = routed(ctx, &Restarting::of(fillers, asker, adapter), wanted).await;
    Some(Wiring::settled(CONNECTION.to_owned(), state))
}

/// Ask the adapter `restarting` holds what way out of the machine its upstream holds and,
/// where it is not `wanted` or was not started again to read it, journal and write `wanted`
/// and start the upstream again; on a rehearsal, say what would be written.
async fn routed(ctx: &Ctx, restarting: &Restarting, wanted: &RouteOut) -> State {
    let intake = intake::Adapter(restarting.adapter().clone());
    let held = match intake.route_out().await {
        Ok(held) => held,
        Err(failure) => return crate::seed::unreached(&failure),
    };
    let owed = match restarting.owes(ctx) {
        Ok(owed) => owed,
        Err(untold) => return untold,
    };
    if held == *wanted && !owed {
        return restarting.already(ctx).await;
    }
    if ctx.dry_run {
        return restarting.would(
            Some(crate::egress::said(&held)),
            &crate::egress::said(wanted),
        );
    }
    let service = restarting.upstream();
    let route = Kind::RoutedOut {
        service: service.to_owned(),
        previous: held,
        current: wanted.clone(),
    };
    if let Err(detail) = journalled(ctx, service, route, "route") {
        return State::Failed { detail };
    }
    let writing = async {
        let written = intake.set_route_out(wanted).await;
        written.map(|()| Applied::OnRestart)
    };
    restarting.applying(ctx, Box::pin(writing)).await
}

#[cfg(test)]
mod tests;
