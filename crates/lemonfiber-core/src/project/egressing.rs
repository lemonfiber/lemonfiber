//! The egress written beside each service declaring `egress` that carries it to a host, and
//! each such service held back where none can be: its own profile, which no start
//! activates, and no network at all. A service whose egress would carry it to no host has
//! none written and no proxy, and no route off the host still.

use std::collections::{BTreeMap, BTreeSet};

use lemonfiber_manifest::container::{Constant, Posture, UserMode, Value};

use super::entry::{literal, Carried, Unit};
use super::inputs::Inputs;
use super::{Project, Reading, UNEGRESSED};
use crate::egress::Unegressed;
use crate::ports::service::RouteOut;
use crate::topology::{Placed, Topology};

/// What the project writes for its services declaring egress.
pub(super) struct Egressing<'a> {
    /// Each service declaring egress no egress can be written for, and why.
    unegressed: BTreeMap<String, Unegressed>,
    /// Each egress written.
    egresses: Vec<Written>,
    /// Each service declaring egress that carries it to no host, which has none written.
    bare: Vec<String>,
    /// The image an egress runs, where one is pinned.
    image: Option<&'a str>,
}

/// One egress written beside its service.
struct Written {
    /// The service it carries.
    service: String,
    /// Its id.
    id: String,
    /// The hosts it carries its service to.
    carried: BTreeSet<String>,
    /// Its environment: the hosts it carries its service to, and the addresses of the
    /// engine's host it carries it to none of.
    handed: BTreeMap<String, Value>,
}

impl Project {
    /// The id of the egress written beside each of `services` declaring egress.
    #[must_use]
    pub fn egresses_of(&self, services: &[String]) -> Vec<String> {
        services
            .iter()
            .filter(|service| {
                self.routes_out
                    .get(*service)
                    .is_some_and(|route| route.proxy.is_some())
            })
            .map(|service| crate::egress::of(service))
            .collect()
    }
}

impl<'a> Egressing<'a> {
    /// What `inputs`' services declaring egress come to, as `reading` answers the image an
    /// egress runs, the settings that open more hosts and the addresses of the engine's host.
    pub(super) fn of(inputs: &Inputs, reading: &Reading<'a>) -> Self {
        let mut unegressed = BTreeMap::new();
        let mut egresses = Vec::new();
        let mut bare = Vec::new();
        for egressed in &inputs.egressed {
            match (&egressed.written, reading.egress) {
                (None, _) => {
                    unegressed.insert(egressed.service.clone(), Unegressed::Taken);
                }
                (Some(_), None) => {
                    unegressed.insert(egressed.service.clone(), Unegressed::Unpinned);
                }
                (Some(_), Some(_)) if reading.host.is_empty() => {
                    unegressed.insert(egressed.service.clone(), Unegressed::Unaddressed);
                }
                (Some(_), Some(_)) if !egressed.carrying => {
                    bare.push(egressed.service.clone());
                }
                (Some(id), Some(_)) => {
                    let carried = crate::egress::carried(&egressed.egress, reading.setting);
                    let handed = BTreeMap::from([
                        (
                            crate::egress::HOSTS.to_owned(),
                            Value::Constant(Constant::Text(crate::egress::joined(&carried))),
                        ),
                        (
                            crate::egress::HOST_ADDRESSES.to_owned(),
                            Value::Constant(Constant::Text(crate::fence::addresses(
                                &crate::fence::outside(reading.host),
                            ))),
                        ),
                    ]);
                    egresses.push(Written {
                        service: egressed.service.clone(),
                        id: id.clone(),
                        carried,
                        handed,
                    });
                }
            }
        }
        Self {
            unegressed,
            egresses,
            bare,
            image: reading.egress,
        }
    }

    /// `unit`, written under [`UNEGRESSED`] where it is a service declaring egress no
    /// egress can be written for.
    pub(super) fn held_back<'u>(&self, mut unit: Unit<'u>) -> Unit<'u> {
        if self.unegressed.contains_key(unit.id) {
            unit.held = Some(UNEGRESSED);
        }
        unit
    }

    /// An egress for each service of `units` one is written for, in that service's
    /// profile, so the two start together.
    pub(super) fn units(&self, units: &[Unit<'_>]) -> Vec<Unit<'_>> {
        self.egresses
            .iter()
            .filter_map(|written| {
                let service = units.iter().find(|unit| unit.id == written.service)?;
                Some(written.unit(service, self.image?))
            })
            .collect()
    }

    /// Each of `units` an egress is written for, carried through it, reaching every other
    /// of `units` directly.
    pub(super) fn carry(&self, units: &mut [Unit<'_>]) {
        let ids: Vec<String> = units.iter().map(|unit| unit.id.to_owned()).collect();
        for unit in units.iter_mut() {
            unit.carried = self
                .egresses
                .iter()
                .find(|written| written.service == unit.id)
                .map(|written| Carried {
                    through: written.id.clone(),
                    beside: ids
                        .iter()
                        .filter(|id| **id != written.service)
                        .cloned()
                        .collect(),
                });
        }
    }

    /// Nowhere, where `id` is held back for want of its egress: it is placed on no network.
    pub(super) fn placed(&self, id: &str) -> Option<Placed> {
        self.unegressed.contains_key(id).then_some(Placed::Nowhere)
    }

    /// The way out of the machine each service declaring egress is handed: through the
    /// egress written for it to the hosts it carries it to, or through no proxy to no host
    /// where none is written for carrying it to none, and directly to every service it
    /// reaches by name in `topology` that `placed` writes somewhere and every name `resolved`
    /// answers for it.
    pub(super) fn routes(
        &self,
        topology: &Topology,
        placed: &dyn Fn(&str) -> Placed,
        resolved: &dyn Fn(&str) -> &'static [&'static str],
    ) -> BTreeMap<String, RouteOut> {
        let direct = |service: &str| {
            topology
                .beside(service)
                .into_iter()
                .filter(|other| !matches!(placed(other), Placed::Nowhere))
                .chain(resolved(service).iter().map(|name| (*name).to_owned()))
                .collect()
        };
        let written = self.egresses.iter().map(|written| {
            let route = RouteOut {
                proxy: Some(crate::egress::proxy(&written.id)),
                carried: written.carried.clone(),
                direct: direct(&written.service),
            };
            (written.service.clone(), route)
        });
        let bare = self.bare.iter().map(|service| {
            let route = RouteOut {
                proxy: None,
                carried: BTreeSet::new(),
                direct: direct(service),
            };
            (service.clone(), route)
        });
        written.chain(bare).collect()
    }

    /// Each service declaring egress held back, and why.
    pub(super) fn unegressed(&self) -> Vec<(String, Unegressed)> {
        self.unegressed
            .iter()
            .map(|(service, why)| (service.clone(), *why))
            .collect()
    }
}

impl Written {
    /// The egress, running `image` in the profile of `service`, the one it carries, with
    /// the hosts it is handed, confined with no capability, mount or published port.
    fn unit(&self, service: &Unit<'_>, image: &str) -> Unit<'_> {
        Unit {
            id: &self.id,
            profile: service.profile.clone(),
            held: service.held,
            image: literal(image),
            published: Vec::new(),
            contract: None,
            exporter: None,
            library: crate::project::entry::Library::Apart,
            config_path: None,
            config_ro: true,
            mounts: &[],
            pictures: None,
            shares: None,
            rehearses: None,
            tmpfs: &[],
            env: &self.handed,
            user: UserMode::Image,
            posture: Posture::Confined,
            mem_limit_mib: Some(crate::egress::MEMORY_MIB),
            processes: crate::egress::PROCESSES,
            shape: None,
            secrets_file: None,
            command: Vec::new(),
            checked: None,
            waits: Vec::new(),
            dns_search: &[],
            hostname: None,
            granted: &[],
            reaches_host: false,
            schedule: None,
            carried: None,
            awaits: None,
            last_rules: None,
        }
    }
}

#[cfg(test)]
mod tests;
