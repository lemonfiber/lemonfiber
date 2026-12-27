//! What each service holding a network namespace answers for the services running in it: the
//! ports they publish, their names, and the name one of them reaches this machine by, none
//! of which a container sharing another's network is given itself.

use std::collections::{BTreeMap, BTreeSet};

use super::entry::{ports, Entry, Unit, Values};
use crate::topology::{Placed, Topology};

/// What each service holding a network namespace answers for those running in it, by its id.
#[derive(Debug, Default)]
pub(super) struct Housed {
    /// The ports they publish.
    ports: BTreeMap<String, Vec<String>>,
    /// Their ids.
    inside: BTreeMap<String, Vec<String>>,
    /// Each one of which reaches this machine by the name containers do.
    reaching: BTreeSet<String>,
}

impl Housed {
    /// What `topology` has each service answer for those of `units` running in its network
    /// namespace, publishing as `values` say; for one `placed` holds back, its ports alone.
    pub(super) fn of(
        units: &[Unit<'_>],
        topology: &Topology,
        placed: &dyn Fn(&str) -> Placed,
        values: &Values<'_>,
    ) -> Self {
        let mut housed = Self::default();
        for unit in units {
            let Some(root) = topology.namespace(unit.id) else {
                continue;
            };
            housed
                .ports
                .entry(root.to_owned())
                .or_default()
                .extend(ports(unit, values));
            if !matches!(placed(unit.id), Placed::Inside(_)) {
                continue;
            }
            housed
                .inside
                .entry(root.to_owned())
                .or_default()
                .push(unit.id.to_owned());
            if unit.reaches_host {
                housed.reaching.insert(root.to_owned());
            }
        }
        housed
    }

    /// Write on `entry`, that of `id`, what `id` answers for the services running in its
    /// network namespace.
    pub(super) fn written(&mut self, id: &str, entry: &mut Entry) {
        entry
            .ports
            .extend(self.ports.remove(id).unwrap_or_default());
        entry.answer_for(self.inside.get(id).map_or(&[], Vec::as_slice));
        if self.reaching.contains(id) {
            entry.reach_host();
        }
    }
}
