//! The household's proxy, applied the routing table: a route for every household service,
//! the stack's own and every installed plugin's, at its label in front of the operator's
//! domain, and none to the proxy itself.
//!
//! What is applied replaces what the proxy serves, so the table is the whole of it. The
//! proxy keeps how it holds TLS: that is the proxy's to say, and the table carries back
//! what it answered.

use std::collections::BTreeSet;

use lemonfiber_contract::capabilities::proxy::front;
use lemonfiber_manifest::Service;

use super::restarting::Restarting;
use super::Ctx;
use crate::app::engine::Containers;
use crate::app::targets::{spoken, Spoken};
use crate::baseline::Baseline;
use crate::error::Remedy;
use crate::model::Unsettled;
use crate::plugin::Installed;
use crate::ports::service::{Proxying, Route, Routing};
use crate::seed::{State, Wiring};
use crate::wiring::Fillers;

/// What the report calls this connection.
pub(super) const CONNECTION: &str = "The proxy's routes";

/// Hold the filler of `proxy.front` to a route for every household service of the stack's
/// `services` and the `installed` plugins, where it speaks the contract, save each one
/// closed to the household while `baseline` does not record lemonfiber holding it.
pub(super) async fn seed_routes(
    ctx: &Ctx,
    services: &[Service],
    installed: &[Installed],
    fillers: &Fillers,
    baseline: &Baseline,
) -> Option<Wiring> {
    let (proxy, itself) = asked(ctx, fillers).await?;
    let domain = crate::settings::household_domain(ctx);
    let unopened = super::owning::kept_closed(ctx, fillers, (services, installed), baseline);
    let routes = crate::plugin::stack_routes(services, installed, &domain)
        .into_iter()
        .chain(crate::plugin::household_routes(installed, &domain))
        .filter(|route| route.host != itself && !unopened.contains(&route.host))
        .collect();
    Some(settled(routed(ctx, &proxy, routes).await))
}

/// Apply `routes` to the proxy, keeping the TLS it holds, where it serves anything else.
async fn routed(ctx: &Ctx, proxy: &Restarting, routes: Vec<Route>) -> State {
    let fronting = front::Adapter(proxy.adapter().clone());
    let served = match fronting.routing().await {
        Ok(served) => served,
        Err(failure) => return crate::seed::unreached(&failure),
    };
    let wanted = Routing {
        tls: served.tls.clone(),
        routes,
    };
    if served == wanted {
        return State::AlreadyWired;
    }
    if ctx.dry_run {
        return proxy.would(Some(said(&served)), &said(&wanted));
    }
    proxy.taken_up(ctx, fronting.apply(&wanted).await).await
}

/// The filler of `proxy.front`, where it speaks the contract, and the id of the proxy
/// itself: the upstream it fronts, or the filler where it fronts none.
async fn asked(ctx: &Ctx, fillers: &Fillers) -> Option<(Restarting, String)> {
    let (asker, _) = fillers.filling(front::CAPABILITY)?;
    match spoken(ctx, asker, front::CAPABILITY, front::MAJOR).await {
        Spoken::Over(adapter) => Some((
            Restarting::of(fillers, asker, adapter),
            fillers.proxy().unwrap_or(asker).id.clone(),
        )),
        Spoken::Unanswered | Spoken::Not => None,
    }
}

/// Apply the proxy the routing table again, as installing, updating or removing a plugin
/// or changing the domain owes it, and say how that came out: nothing where the stack or
/// the record of what is installed cannot be read, or nothing speaks `proxy.front`.
pub(crate) async fn refront(ctx: &Ctx) -> Option<State> {
    let (services, installed, fillers) = super::managed(ctx)?;
    let (baseline, _) = super::load_baseline(ctx).starting();
    seed_routes(ctx, &services, &installed, &fillers, &baseline)
        .await
        .map(|wiring| wiring.state)
}

/// Bring the ports the proxy publishes up to date, once, where what is installed is no longer
/// `before`: what an act that installs, updates or removes plugins owes when it ends. Why it did
/// not come through, where it did not.
pub(crate) async fn republished_since(ctx: &Ctx, before: &[Installed]) -> Option<Unsettled> {
    if crate::app::plugins::read_or_empty(ctx).installed() == before {
        return None;
    }
    republished(ctx).await
}

/// The service behind each route the proxy serves now: none where no proxy lemonfiber writes
/// routes to runs, and nothing where one runs and does not say.
pub(super) async fn routed_to(ctx: &Ctx, fillers: &Fillers) -> Option<BTreeSet<String>> {
    let writes = fillers
        .filling(front::CAPABILITY)
        .filter(|(asker, _)| asker.contracted(front::CAPABILITY, front::MAJOR))
        .map(|(asker, _)| fillers.proxy().unwrap_or(asker));
    let now = Containers::read(ctx).await;
    if writes.is_none_or(|proxy| !now.unread() && !now.live(&proxy.id)) {
        return Some(BTreeSet::new());
    }
    let (proxy, _) = asked(ctx, fillers).await?;
    let served = front::Adapter(proxy.adapter().clone()).routing().await;
    let routes = served.ok()?.routes;
    Some(routes.into_iter().map(|route| route.host).collect())
}

/// The id of the proxy; nothing where the stack or the record of what is installed cannot be
/// read, or nothing is one.
pub(crate) fn proxying(ctx: &Ctx) -> Option<String> {
    let (_, _, fillers) = super::managed(ctx)?;
    fillers.proxy().map(|proxy| proxy.id.clone())
}

/// Create the proxy's container again where the ports the project publishes on it for the
/// services only it reaches are others than it runs with, as installing, updating or
/// removing a plugin leaves them, and wait until it answers: why it did not come
/// through, where it did not.
pub(crate) async fn republished(ctx: &Ctx) -> Option<Unsettled> {
    let proxy = proxying(ctx)?;
    if !crate::app::project::outdated(ctx, &proxy).await {
        return None;
    }
    let named = [proxy];
    let brought = crate::settings::restarting::brought_up(ctx, &named, &[]);
    let why = Box::pin(brought).await.err()?;
    Some(Unsettled {
        step: format!("The ports {} publishes", named.concat()),
        why: why.said(),
        remedy: Remedy::new("Start the stack, which tries it again").with_detail("lemonfiber up"),
    })
}

/// Every route the proxy serves now: none where nothing speaks `proxy.front` or it does
/// not answer.
pub(crate) async fn served(ctx: &Ctx) -> Vec<Route> {
    let Some((_, _, fillers)) = super::managed(ctx) else {
        return Vec::new();
    };
    let Some((proxy, _)) = asked(ctx, &fillers).await else {
        return Vec::new();
    };
    front::Adapter(proxy.adapter().clone())
        .routing()
        .await
        .map(|served| served.routes)
        .unwrap_or_default()
}

/// A routing table by the names it answers.
fn said(routing: &Routing) -> String {
    if routing.routes.is_empty() {
        return "no names".to_owned();
    }
    routing
        .routes
        .iter()
        .map(|route| route.name.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

/// This connection, resting in `state`.
fn settled(state: State) -> Wiring {
    Wiring::settled(CONNECTION.to_owned(), state)
}
