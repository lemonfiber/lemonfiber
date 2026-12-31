//! The household's proxy, applied the routing table: a route for every household service,
//! the stack's own and every installed plugin's, at its label in front of the operator's
//! domain, and none to the proxy itself.
//!
//! What is applied replaces what the proxy serves, so the table is the whole of it. The
//! proxy keeps how it holds TLS: that is the proxy's to say, and the table carries back
//! what it answered.

use lemonfiber_contract::capabilities::proxy::front;
use lemonfiber_manifest::Service;

use super::restarting::Restarting;
use super::Ctx;
use crate::app::targets::{spoken, Spoken};
use crate::baseline::Baseline;
use crate::error::Remedy;
use crate::model::Unsettled;
use crate::plugin::Installed;
use crate::ports::service::{Failure, Proxying, Route, Routing};
use crate::seed::{State, Wiring};
use crate::wiring::Fillers;

mod open;

/// What the report calls this connection.
pub(super) const CONNECTION: &str = "The proxy's routes";

/// A proxy whose configuration somebody changed, left as they made it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Changed {
    /// What the proxy says of it with how to go on, where the stack directory is, and each
    /// address that may be open though it ought not to be.
    pub(crate) said: String,
    /// What the addresses lemonfiber had it serve come to.
    pub(crate) left: Left,
}

/// What the addresses lemonfiber last had a proxy serve come to, which serves by a
/// configuration somebody changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Left {
    /// Each of them is one it ought to serve.
    Wanted,
    /// One of them ought to be closed.
    Open,
    /// They are on no record.
    Unknown,
}

/// How the proxy stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Fronted {
    /// Its configuration is lemonfiber's own, or it does not say.
    Held(State),
    /// Somebody changed its configuration.
    Changed(Changed),
}

/// Hold the filler of `proxy.front` to a route for every household service of the stack's
/// `services` and the `installed` plugins, where it speaks the contract, save each one
/// kept off the household while `baseline` records no claim of it.
pub(super) async fn seed_routes(
    ctx: &Ctx,
    services: &[Service],
    installed: &[Installed],
    fillers: &Fillers,
    baseline: &mut Baseline,
) -> Option<Wiring> {
    let fronted = fronted(ctx, (services, installed), fillers, baseline).await?;
    Some(settled(match fronted {
        Fronted::Held(state) => state,
        Fronted::Changed(changed) => State::LeftOff {
            reason: changed.said,
        },
    }))
}

/// How the proxy stands once it is held to its routes, what it serves then kept in
/// `baseline`; nothing where nothing speaks `proxy.front`.
async fn fronted(
    ctx: &Ctx,
    (services, installed): (&[Service], &[Installed]),
    fillers: &Fillers,
    baseline: &mut Baseline,
) -> Option<Fronted> {
    let (proxy, itself) = asked(ctx, fillers).await?;
    let domain = crate::settings::household_domain(ctx);
    let kept_off = super::owning::kept_off(fillers, installed, baseline);
    let routes: Vec<Route> = crate::plugin::stack_routes(services, installed, &domain)
        .into_iter()
        .chain(crate::plugin::household_routes(installed, &domain))
        .filter(|route| route.host != itself && !kept_off.contains(&route.host))
        .collect();
    let (fronted, serves) = match routed(ctx, &proxy, routes.clone()).await {
        Ok(state) => {
            let serves = matches!(
                state,
                State::Wired | State::Restarted { .. } | State::AlreadyWired
            );
            (Fronted::Held(state), serves)
        }
        Err(said) => {
            let open = open::open(baseline, &itself, &routes);
            let unknown = open.is_none();
            (
                Fronted::Changed(changed(ctx, &said, open.as_deref())),
                unknown,
            )
        }
    };
    if serves && !ctx.dry_run {
        open::served(baseline, &itself, &routes, ctx.stamp());
    }
    Some(fronted)
}

/// A changed configuration of which the proxy says `said`, with `open` as the addresses that
/// ought to be closed, or nothing where none lemonfiber had it serve is on record.
fn changed(ctx: &Ctx, said: &str, open: Option<&[Route]>) -> Changed {
    let at = crate::app::project::directory(ctx).unwrap_or_default();
    let mut said = format!("{said} The stack directory is {}.", at.display());
    let left = match open.map(open::said) {
        None => Left::Unknown,
        Some(None) => Left::Wanted,
        Some(Some(still)) => {
            said = format!("{said} {still}.");
            Left::Open
        }
    };
    Changed { said, left }
}

/// Apply `routes` to the proxy, keeping the TLS it holds, where it serves anything else.
///
/// # Errors
///
/// What the proxy says of its configuration and how to go on, where somebody changed it: it
/// then answers `disallowed`, and is left as they made it.
async fn routed(ctx: &Ctx, proxy: &Restarting, routes: Vec<Route>) -> Result<State, String> {
    let fronting = front::Adapter(proxy.adapter().clone());
    let served = match fronting.routing().await {
        Ok(served) => served,
        Err(Failure::Disallowed { detail, .. }) => return Err(detail),
        Err(failure) => return Ok(crate::seed::unreached(&failure)),
    };
    let wanted = Routing {
        tls: served.tls.clone(),
        routes,
    };
    if served == wanted {
        return Ok(State::AlreadyWired);
    }
    if ctx.dry_run {
        return Ok(proxy.would(Some(said(&served)), &said(&wanted)));
    }
    Ok(proxy.taken_up(ctx, fronting.apply(&wanted).await).await)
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
/// the record of what is installed cannot be read, or nothing speaks `proxy.front`. A baseline
/// that was lost is not written over, which the next seed says.
pub(crate) async fn refront(ctx: &Ctx) -> Option<Fronted> {
    let (services, installed, fillers) = super::managed(ctx)?;
    let (mut baseline, lost) = super::load_baseline(ctx).starting();
    let before = baseline.clone();
    let fronted = fronted(ctx, (&services, &installed), &fillers, &mut baseline).await;
    if !lost && baseline != before {
        super::save_baseline(ctx, &baseline);
    }
    fronted
}

/// The proxy's changed configuration, read and nothing written: nothing where it is
/// lemonfiber's own, the proxy does not say, or there is none.
pub(crate) async fn found_changed(ctx: &Ctx) -> Option<crate::doctor::rerouting::Changed> {
    match refront(&ctx.clone().rehearsing()).await? {
        Fronted::Changed(changed) => Some(crate::doctor::rerouting::Changed {
            said: changed.said,
            open: changed.left == Left::Open,
        }),
        Fronted::Held(_) => None,
    }
}

/// Bring the ports the proxy publishes up to date, and tell each service the name this machine
/// has now, once, where what is installed is no longer `before`: what an act that installs,
/// updates or removes plugins owes when it ends. Why each did not come through, where it did not.
pub(crate) async fn republished_since(ctx: &Ctx, before: &[Installed]) -> Vec<Unsettled> {
    if crate::app::plugins::read_or_empty(ctx).installed() == before {
        return Vec::new();
    }
    let ports = republished(ctx).await;
    ports
        .into_iter()
        .chain(super::retelling::retold(ctx).await)
        .collect()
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
        why: why.reason(),
        remedy: Remedy::new("Start the stack, which tries it again").with_detail("lemonfiber up"),
        kept: false,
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
