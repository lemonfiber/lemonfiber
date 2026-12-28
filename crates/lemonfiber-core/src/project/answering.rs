//! Every address the household reaches a service at, for the variable its manifest marks as
//! holding them.

use std::collections::BTreeMap;

use lemonfiber_manifest::container::{DOMAIN, LAN_HOST};
use lemonfiber_manifest::Manifest;
use lemonfiber_plugin::refusing::shipped_label;

use super::entry::{Tier, Unit};
use super::Reading;
use crate::door::Place;
use crate::platform::Environment;
use crate::plugin::{stack_lan, Installed, Placed, Reached};

/// Where this machine is, and how each service of the project answers there.
pub(super) struct Answering<'a> {
    /// By each service's id, its label under the household's domain and the port the stack's
    /// proxy publishes in its place, where it has either.
    services: BTreeMap<&'a str, (Option<&'a str>, Option<u16>)>,
    /// What this machine calls itself.
    machine: Option<&'a str>,
    /// The address recorded for the household's links.
    recorded: Option<String>,
    /// The domain recorded for the household's names.
    domain: Option<String>,
    /// The platform.
    environment: Environment,
}

impl<'a> Answering<'a> {
    /// Where `manifest`'s services and `installed`'s answer, as `reading` says.
    pub(super) fn of(
        manifest: &'a Manifest,
        installed: &'a [Installed],
        reading: &Reading<'a>,
    ) -> Self {
        let stacked = super::inputs::written(manifest, installed).map(|service| {
            let answers = (shipped_label(&service.id), stack_lan(service));
            (service.id.as_str(), answers)
        });
        let placed = installed
            .iter()
            .flat_map(|one| &one.services)
            .map(|placed| {
                let label = placed.reached.as_ref().and_then(Reached::hostname);
                (placed.service.as_str(), (label, Placed::lan(placed)))
            });
        Self {
            services: stacked.chain(placed).collect(),
            machine: reading.machine,
            recorded: (reading.setting)(LAN_HOST),
            domain: (reading.setting)(DOMAIN),
            environment: reading.environment,
        }
    }

    /// Every address the household reaches `unit` at: on the port it is published to the
    /// household on, or the stack's proxy publishes in its place, and by its name; by its name
    /// and from this machine alone where neither is; none where it is published nowhere.
    pub(super) fn reached(&self, unit: &Unit<'_>) -> Vec<String> {
        let (label, proxied) = self.services.get(unit.id).copied().unwrap_or_default();
        let household = unit
            .published
            .iter()
            .find(|(tier, ..)| *tier == Tier::Household)
            .map(|(_, port, _)| *port)
            .or(proxied);
        let handed = household.is_some();
        let place = Place {
            named: self.machine.filter(|_| handed),
            recorded: self.recorded.as_deref().filter(|_| handed),
            domain: self.domain.as_deref(),
            environment: self.environment,
        };
        household
            .or_else(|| unit.published.first().map(|(_, port, _)| *port))
            .map(|port| crate::door::reached_at(label, port, &place))
            .unwrap_or_default()
    }
}
