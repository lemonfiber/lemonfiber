//! How the household reaches the parts that belong to whoever comes to them first now, as the
//! engine and the proxy say, whatever lemonfiber's record says of them.

use std::collections::BTreeSet;

use lemonfiber_manifest::Service;

use super::opening::{every, first_come, household, unspoken};
use super::Ctx;
use crate::baseline::Baseline;
use crate::plugin::{Installed, Reached};
use crate::ports::docker::{Container, Lifecycle, Published};
use crate::wiring::Fillers;

/// The stack, every service held back kept, and every container the engine holds of it.
pub(super) struct Seen {
    services: Vec<Service>,
    installed: Vec<Installed>,
    fillers: Fillers,
    containers: Vec<Container>,
    /// Whether the engine did not say which containers it holds.
    unlisted: bool,
    /// Whether the operator keeps what the household reaches on this machine alone.
    kept_here: bool,
}

impl Seen {
    /// What stands now; nothing where the stack cannot be read, or where the household reaches
    /// no part that belongs to whoever comes to it first.
    pub(super) async fn now(ctx: &Ctx) -> Option<Self> {
        let crate::seed::run::Watched {
            services,
            installed,
            addressed: fillers,
        } = every(ctx)?;
        let reached = household(&services, &installed);
        let spoken = first_come(&fillers).any(|(part, _)| reached.contains(part.id.as_str()));
        let stack = (services.as_slice(), installed.as_slice());
        if !spoken && unspoken(&fillers, stack, &Baseline::new()).is_empty() {
            return None;
        }
        let listed = ctx.seams.engine.list(&ctx.settings.project).await;
        Some(Self {
            services,
            installed,
            fillers,
            unlisted: listed.is_err(),
            containers: listed.unwrap_or_default(),
            kept_here: crate::app::targets::recorded_secret(ctx, crate::config::LAN_BIND_KEY)
                .and_then(|address| address.parse::<std::net::IpAddr>().ok())
                .is_some_and(|address| address.is_loopback()),
        })
    }

    /// Whether the engine did not say which containers it holds.
    pub(super) const fn unlisted(&self) -> bool {
        self.unlisted
    }

    /// The id of the proxy, where there is one.
    pub(super) fn proxy(&self) -> Option<&str> {
        self.fillers.proxy().map(|proxy| proxy.id.as_str())
    }

    /// What the part `id` is called.
    pub(super) fn called<'a>(&'a self, id: &'a str) -> &'a str {
        self.fillers
            .service(id)
            .map_or(id, |part| part.name.as_str())
    }

    /// Each of `closed` the household can reach all the same, or may: at a port of its own, at
    /// one the proxy publishes in its place, or by a name the proxy still serves, or, for one that
    /// runs, does not say whether it serves.
    pub(super) async fn still_reached(
        &self,
        ctx: &Ctx,
        closed: &BTreeSet<String>,
    ) -> BTreeSet<String> {
        if closed.is_empty() {
            return BTreeSet::new();
        }
        let routed = super::super::fronting::routed_to(ctx, &self.fillers).await;
        let named = self.named(ctx);
        closed
            .iter()
            .filter(|id| {
                self.open_at(id).next().is_some()
                    || self.doorway(id).is_some_and(|door| self.opens(door))
                    || match &routed {
                        Some(routed) => routed.contains(*id),
                        None => named.contains(*id) && (self.unlisted || self.runs(id)),
                    }
            })
            .cloned()
            .collect()
    }

    /// Each part that is none of `closed` and runs without the port the household reaches it
    /// at; none where the operator keeps that port on this machine alone.
    pub(super) fn unpublished(&self, closed: &BTreeSet<String>) -> BTreeSet<String> {
        if self.kept_here {
            return BTreeSet::new();
        }
        let reached = household(&self.services, &self.installed);
        first_come(&self.fillers)
            .map(|(part, _)| part.id.as_str())
            .filter(|id| reached.contains(id) && !closed.contains(*id) && self.runs(id))
            .filter(|id| {
                self.doorway(id)
                    .is_some_and(|door| self.runs(door.0) && !self.opens(door))
            })
            .map(str::to_owned)
            .collect()
    }

    /// The service publishing the port the household reaches the part `id` at, and that port;
    /// nothing where it is reached by its name alone; for one of the stack's own, the one the proxy
    /// publishes in its place.
    fn doorway<'a>(&'a self, id: &'a str) -> Option<(&'a str, u16)> {
        let placed = self
            .installed
            .iter()
            .flat_map(|plugin| &plugin.services)
            .find(|placed| placed.service == id);
        let Some(placed) = placed else {
            let own = self.services.iter().find(|service| service.id == id)?;
            return self.proxy().zip(crate::plugin::stack_lan(own));
        };
        let Some(Reached::Household { port, .. }) = &placed.reached else {
            return None;
        };
        let publisher = if placed.lan().is_some() {
            self.proxy()?
        } else {
            id
        };
        Some((publisher, *port))
    }

    /// Whether a container of `publisher` answers on `port` beyond this machine.
    fn opens(&self, (publisher, port): (&str, u16)) -> bool {
        self.open_at(publisher).any(|one| one.port == port)
    }

    /// Whether a container of `service` is up, or on its way there.
    fn runs(&self, service: &str) -> bool {
        self.containers.iter().any(|one| {
            one.service == service
                && matches!(one.lifecycle, Lifecycle::Running | Lifecycle::Restarting)
        })
    }

    /// Every port a container of `service` answers on beyond this machine.
    fn open_at<'a>(&'a self, service: &'a str) -> impl Iterator<Item = &'a Published> {
        self.containers
            .iter()
            .filter(move |one| one.service == service)
            .flat_map(|one| &one.published)
            .filter(|one| !one.address.is_loopback())
    }

    /// Each service the household's proxy is given a route to once it is open.
    fn named(&self, ctx: &Ctx) -> BTreeSet<String> {
        let domain = crate::settings::household_domain(ctx);
        crate::plugin::stack_routes(&self.services, &self.installed, &domain)
            .into_iter()
            .chain(crate::plugin::household_routes(&self.installed, &domain))
            .map(|route| route.host)
            .collect()
    }
}
