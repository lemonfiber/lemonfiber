//! How the household reaches the parts that belong to whoever comes to them first now, as the
//! engine and the proxy say, whatever lemonfiber's record says of them.

use std::collections::BTreeSet;

use lemonfiber_manifest::{Bind, Service};

use super::opening::{first_come, household};
use super::Ctx;
use crate::plugin::{Installed, Reached};
use crate::ports::docker::{Container, Lifecycle, Published};
use crate::wiring::Fillers;

/// The stack as a seed acts on it, and every container the engine holds of it.
pub(super) struct Seen {
    services: Vec<Service>,
    installed: Vec<Installed>,
    fillers: Fillers,
    containers: Vec<Container>,
    /// Whether the operator keeps what the household reaches on this machine alone.
    kept_here: bool,
}

impl Seen {
    /// What stands now; nothing where the stack cannot be read, or where the household reaches
    /// no part that belongs to whoever comes to it first.
    pub(super) async fn now(ctx: &Ctx) -> Option<Self> {
        let (services, installed, fillers) = crate::seed::run::managed(ctx)?;
        let reached = household(&services, &installed);
        if !first_come(&fillers).any(|(part, _)| reached.contains(part.id.as_str())) {
            return None;
        }
        let listed = ctx.seams.engine.list(&ctx.settings.project).await;
        Some(Self {
            services,
            installed,
            fillers,
            containers: listed.unwrap_or_default(),
            kept_here: crate::app::targets::recorded_secret(ctx, crate::config::LAN_BIND_KEY)
                .and_then(|address| address.parse::<std::net::IpAddr>().ok())
                .is_some_and(|address| address.is_loopback()),
        })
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
    /// one the proxy publishes in its place, or by a name the proxy still serves or does not say
    /// whether it serves.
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
                    || self.doorway(id).is_some_and(|(publisher, port)| {
                        self.open_at(publisher).any(|one| one.port == port)
                    })
                    || routed.as_ref().unwrap_or(&named).contains(*id)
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
                self.doorway(id).is_some_and(|(publisher, port)| {
                    self.runs(publisher) && !self.open_at(publisher).any(|one| one.port == port)
                })
            })
            .map(str::to_owned)
            .collect()
    }

    /// The service publishing the port the household reaches the part `id` at, and that port;
    /// nothing where it is reached by its name alone.
    fn doorway<'a>(&'a self, id: &'a str) -> Option<(&'a str, u16)> {
        let own = self
            .services
            .iter()
            .filter(|service| service.id == id && service.bind == Some(Bind::Lan))
            .find(|_| !crate::project::moved_in_place(&self.installed, id));
        let (in_its_place, port) = match own {
            Some(service) => (crate::plugin::stack_lan(service), service.port),
            None => self
                .installed
                .iter()
                .flat_map(|plugin| &plugin.services)
                .find(|placed| placed.service == id)
                .map(|placed| match &placed.reached {
                    Some(Reached::Household { port, .. }) => (placed.lan(), Some(*port)),
                    _ => (None, None),
                })?,
        };
        match in_its_place {
            Some(port) => Some((self.proxy()?, port)),
            None => Some((id, port?)),
        }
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
