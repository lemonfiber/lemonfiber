//! The VPN guards a project writes, and how the network of each is held closed until its own
//! rules stand.

use std::collections::BTreeSet;

use lemonfiber_manifest::container::Shape;

use super::entry::{lifts, Unit};
use super::Reading;
use crate::fence::lasting::{Family, Lifts};
use crate::topology::{Placed, Topology};

/// One VPN guard the project writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guard {
    /// The service.
    pub service: String,
    /// Where its image reads its last rules, where it says.
    pub last_rules: Option<String>,
    /// What its network is closed over from its first moment.
    pub lifts: Lifts,
    /// Each network it is on.
    pub networks: Vec<String>,
    /// Each service running inside its network.
    pub inside: Vec<String>,
}

impl Guard {
    /// Why the services inside it are held back by the program they wait behind alone, in
    /// words naming it, where they are; `six` says whether it has an IPv6 address.
    #[must_use]
    pub fn alone(&self, six: bool) -> Option<String> {
        if self.inside.is_empty() {
            return None;
        }
        let (guard, inside) = (&self.service, self.inside.join(", "));
        let after = format!(
            "Each service inside it waits until that network is closed, and starts after: {inside}"
        );
        if self.last_rules.is_none() {
            return Some(format!("{} {after}", unruled(guard)));
        }
        let open: Vec<&str> = Family::ALL
            .into_iter()
            .filter(|family| !self.lifts.over(*family) && (six || *family != Family::Six))
            .map(Family::name)
            .collect();
        (!open.is_empty()).then(|| {
            format!(
                "The container engine was not shown to keep the network of {guard} closed over \
                 {} from its first moment, so it is closed once {guard} has closed it itself. \
                 {after}",
                open.join(" and ")
            )
        })
    }
}

/// What is said of the VPN guard `guard` where its manifest does not say where it reads its last
/// rules: that lemonfiber cannot close its network before the guard does, and what that leaves
/// open.
#[must_use]
pub fn unruled(guard: &str) -> String {
    format!(
        "{guard} does not say where it reads its last rules, so lemonfiber cannot close its \
         network from its first moment. Each time {guard} starts, and until it has closed that \
         network itself, a container you put in there yourself can reach the internet past the \
         VPN."
    )
}

/// Each of `units` that ends by refusing the engine's own resolver, as its last rules do.
pub(super) fn lasting(units: &[Unit<'_>]) -> BTreeSet<String> {
    units
        .iter()
        .filter(|unit| unit.last_rules.is_some())
        .map(|unit| unit.id.to_owned())
        .collect()
}

/// Each VPN guard among `units`, placed as `topology` places it, as `reading` answers what
/// the engine takes.
pub(super) fn guards(units: &[Unit<'_>], topology: &Topology, reading: &Reading<'_>) -> Vec<Guard> {
    units
        .iter()
        .filter(|unit| unit.shape == Some(Shape::EgressGuard))
        .map(|unit| {
            let placed = topology
                .placed
                .get(unit.id)
                .cloned()
                .unwrap_or(Placed::Nowhere);
            Guard {
                service: unit.id.to_owned(),
                last_rules: unit.last_rules.map(str::to_owned),
                lifts: lifts(unit, &placed, reading.lifts),
                networks: placed
                    .on()
                    .into_iter()
                    .flat_map(|on| on.keys().cloned())
                    .collect(),
                inside: topology
                    .placed
                    .keys()
                    .filter(|id| topology.namespace(id) == Some(unit.id))
                    .cloned()
                    .collect(),
            }
        })
        .collect()
}
