//! Where a service's ports are published: on its tier's interface, and on loopback beside
//! the one address the household tier is narrowed to.

use std::collections::BTreeSet;

use super::{operated, Unit, Values, HOUSEHOLD, LOOPBACK};
use crate::config::LAN_BIND_KEY;

/// Which interface a published port is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    /// The host's own loopback interface.
    Loopback,
    /// The household's network.
    Household,
}

impl Tier {
    /// The interface written in front of the port, where the household's is `household`.
    pub(crate) const fn interface(self, household: &str) -> &str {
        match self {
            Self::Loopback => LOOPBACK,
            Self::Household => household,
        }
    }
}

/// Every port a stack service publishes, each on its tier, as the host's port and the one
/// it answers on inside its container: none for one declaring egress, which nothing of is
/// published on the host.
pub(in crate::project) fn stack_published(
    service: &lemonfiber_manifest::Service,
) -> Vec<(Tier, u16, u16)> {
    let tier = match service.bind {
        Some(lemonfiber_manifest::Bind::Lan) => Tier::Household,
        Some(lemonfiber_manifest::Bind::Loopback) | None => Tier::Loopback,
    };
    service
        .port
        .map(|port| (tier, port, service.listens.unwrap_or(port)))
        .into_iter()
        .chain(
            service
                .publish
                .iter()
                .map(|further| (tier, further.port, further.listens.unwrap_or(further.port))),
        )
        .filter(|_| service.egress.is_none())
        .collect()
}

/// Whether a stack service publishes a port on the host: one of its own, or its exporter's.
pub(in crate::project) fn stack_publishes(service: &lemonfiber_manifest::Service) -> bool {
    !stack_published(service).is_empty() || (service.egress.is_none() && service.metrics.is_some())
}

/// Every port it publishes on its interface, a household port on loopback beside the one
/// address the household tier is narrowed to, then an adapter's contract port and its
/// exporter's port, each once.
pub(crate) fn ports(unit: &Unit<'_>, values: &Values<'_>) -> Vec<String> {
    let household = operated(values, LAN_BIND_KEY, HOUSEHOLD);
    let beside = narrowed(&household).then_some(LOOPBACK);
    unit.published
        .iter()
        .flat_map(|&(tier, host, inside)| {
            std::iter::once(tier.interface(&household))
                .chain(beside.filter(|_| tier == Tier::Household))
                .map(move |interface| format!("{interface}:{host}:{inside}"))
        })
        .chain(
            unit.contract
                .into_iter()
                .chain(
                    unit.exporter
                        .filter(|exporter| unit.contract != Some(*exporter)),
                )
                .map(|listens| format!("{LOOPBACK}::{listens}")),
        )
        .collect()
}

/// `unit`, where it is one of `closed`, publishing on loopback alone what it publishes on the
/// household's network, as this machine still asks it there; and nothing at all but the port it
/// speaks its own contracts on where it is one of `requested`, the request services an adapter
/// fronts, which nothing here asks at a port of its own before its owner exists.
pub(in crate::project) fn unopened<'a>(
    mut unit: Unit<'a>,
    closed: &BTreeSet<String>,
    requested: &BTreeSet<&str>,
) -> Unit<'a> {
    if closed.contains(unit.id) && requested.contains(unit.id) {
        unit.published.clear();
        unit.exporter = None;
    } else if closed.contains(unit.id) {
        for (tier, ..) in &mut unit.published {
            *tier = Tier::Loopback;
        }
    }
    unit
}

/// Whether `household` narrows the household tier to one address this machine does not
/// reach its services at, which every interface and loopback itself are not.
fn narrowed(household: &str) -> bool {
    household != LOOPBACK
        && household
            .parse::<std::net::IpAddr>()
            .ok()
            .is_none_or(|address| !address.is_unspecified())
}
