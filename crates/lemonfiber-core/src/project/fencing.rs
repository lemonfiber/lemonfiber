//! The fence written beside each service that runs behind one, and each held back where
//! none can be: its own profile, which no start activates, and no network at all.

use std::collections::{BTreeMap, BTreeSet};

use lemonfiber_manifest::container::{Constant, Posture, UserMode, Value};

use super::entry::{literal, Unit};
use super::inputs::Inputs;
use super::{Project, Reading, REPLACED, UNFENCED};
use crate::fence::{Rules, Unfenced};
use crate::topology::{Placed, Topology};

/// What the project writes for its fenced services.
pub(super) struct Fencing<'a> {
    /// Each fenced service no fence can be written for, and why.
    unfenced: BTreeMap<String, Unfenced>,
    /// The setting each service runs behind its fence for, where turning it off lets it run
    /// with none.
    held_by: BTreeMap<String, String>,
    /// Each fence written.
    fences: Vec<Fence>,
    /// The image a fence runs, where one is pinned.
    image: Option<&'a str>,
}

/// One fence written beside its service.
struct Fence {
    /// The service it holds.
    service: String,
    /// Its id.
    id: String,
    /// The rules it holds its service to.
    rules: Rules,
    /// Its environment: the host's addresses it refuses, and the networks it passes where
    /// it holds its service inside the stack.
    handed: BTreeMap<String, Value>,
}

impl Project {
    /// The id of the fence written beside each of `services` running behind one.
    #[must_use]
    pub fn fences_of(&self, services: &[String]) -> Vec<String> {
        services
            .iter()
            .filter_map(|service| self.fences.get(service).cloned())
            .collect()
    }
}

impl<'a> Fencing<'a> {
    /// What `inputs`' fenced services come to, placed as `topology` places them, as
    /// `reading` answers what a fence needs.
    pub(super) fn of(inputs: &Inputs, topology: &Topology, reading: &Reading<'a>) -> Self {
        let ends: Vec<&Topology> = std::iter::once(topology).chain(reading.coming).collect();
        let mut unfenced = BTreeMap::new();
        let mut fences = Vec::new();
        for fenced in &inputs.fenced {
            let networks = fenced
                .fence
                .as_deref()
                .and_then(|fence| answered(fence, topology, reading));
            let why = if fenced.fence.is_none() {
                Some(Unfenced::Taken)
            } else if reading.fence.is_none() {
                Some(Unfenced::Unpinned)
            } else if !reading.nftables {
                Some(Unfenced::Unheld)
            } else if reading.host.is_empty() {
                Some(Unfenced::Unaddressed)
            } else if fenced.rules == Rules::Inward && networks.is_none() {
                Some(Unfenced::Unread)
            } else {
                None
            };
            if let (None, Some(id)) = (&why, &fenced.fence) {
                fences.push(Fence {
                    service: fenced.service.clone(),
                    id: id.clone(),
                    rules: fenced.rules,
                    handed: handed(
                        fenced.rules,
                        reading,
                        networks.as_deref(),
                        &named(id, &ends),
                    ),
                });
            } else {
                unfenced.insert(fenced.service.clone(), why.unwrap_or(Unfenced::Taken));
            }
        }
        Self {
            unfenced,
            held_by: inputs
                .fenced
                .iter()
                .filter_map(|fenced| Some((fenced.service.clone(), fenced.held_by.clone()?)))
                .collect(),
            fences,
            image: reading.fence,
        }
    }

    /// `unit`, written under [`UNFENCED`] where it is a fenced service no fence can be
    /// written for, save a part a choice of filler replaced, which no start asks for.
    pub(super) fn held_back<'u>(&self, mut unit: Unit<'u>) -> Unit<'u> {
        if unit.profile != REPLACED && self.unfenced.contains_key(unit.id) {
            UNFENCED.clone_into(&mut unit.profile);
        }
        unit
    }

    /// A fence for each fenced service of `units` one is written for, in that service's
    /// profile, so the two start together.
    pub(super) fn units<'u>(&'u self, units: &[Unit<'u>]) -> Vec<Unit<'u>> {
        self.fences
            .iter()
            .filter_map(|fence| {
                let service = units.iter().find(|unit| unit.id == fence.service)?;
                Some(fence.unit(service, self.image?))
            })
            .collect()
    }

    /// Where `id` is placed: nowhere where it is held back unfenced, and where `topology`
    /// places it otherwise.
    pub(super) fn placed(&self, id: &str, topology: &Topology) -> Placed {
        if self.unfenced.contains_key(id) {
            return Placed::Nowhere;
        }
        topology.placed.get(id).cloned().unwrap_or(Placed::Nowhere)
    }

    /// The fence written for each service behind one, by the service's id.
    pub(super) fn written(&self) -> BTreeMap<String, String> {
        self.fences
            .iter()
            .map(|fence| (fence.service.clone(), fence.id.clone()))
            .collect()
    }

    /// The setting each fenced service held back waits behind a fence for, where turning it
    /// off lets the service run with none.
    pub(super) fn released_by(&self) -> BTreeMap<String, String> {
        self.held_by
            .iter()
            .filter(|(service, _)| self.unfenced.contains_key(*service))
            .map(|(service, setting)| (service.clone(), setting.clone()))
            .collect()
    }

    /// Each fenced service held back, and why, but the parts a choice of filler `replaced`.
    pub(super) fn unfenced(&self, replaced: &[String]) -> Vec<(String, Unfenced)> {
        self.unfenced
            .iter()
            .filter(|(service, _)| !replaced.contains(service))
            .map(|(service, why)| (service.clone(), *why))
            .collect()
    }
}

impl Fence {
    /// The fence, running `image` in the profile of `service`, the one it holds, with what it
    /// is handed, confined but for the one capability it alone is given. Its container is
    /// known by the name `service` knows itself by, which the two share with the network.
    fn unit<'u>(&'u self, service: &Unit<'u>, image: &str) -> Unit<'u> {
        let inward = self.rules == Rules::Inward;
        Unit {
            id: &self.id,
            profile: service.profile.clone(),
            image: literal(image),
            published: Vec::new(),
            contract: None,
            exporter: None,
            library: crate::project::entry::Library::Apart,
            config_path: None,
            config_ro: true,
            mounts: &[],
            shares: None,
            rehearses: None,
            tmpfs: &[],
            env: &self.handed,
            user: UserMode::Image,
            posture: Posture::Confined,
            mem_limit_mib: Some(crate::fence::MEMORY_MIB),
            processes: crate::project::entry::PROCESSES,
            shape: None,
            secrets_file: None,
            command: if inward {
                crate::fence::STACK.map(str::to_owned).to_vec()
            } else {
                Vec::new()
            },
            checked: None,
            waits: Vec::new(),
            dns_search: if inward { &crate::fence::SEARCHED } else { &[] },
            hostname: service.hostname,
            granted: &crate::fence::GRANTED,
            reaches_host: false,
            schedule: None,
            carried: None,
        }
    }
}

/// Each network the fence `fence` joins as `topology` places it, as `reading` answers it,
/// and each it ends on once every part being installed is, where the engine holds it already;
/// nothing where the engine answered any it joins now unreadably or not at all.
fn answered<'r>(
    fence: &str,
    topology: &Topology,
    reading: &Reading<'r>,
) -> Option<Vec<&'r crate::fence::Answered>> {
    let joined = topology.placed.get(fence).and_then(Placed::on)?;
    let mut networks: BTreeMap<&String, &'r crate::fence::Answered> = joined
        .keys()
        .map(|network| Some((network, reading.networks.get(network)?)))
        .collect::<Option<_>>()?;
    networks.extend(
        reading
            .coming
            .and_then(|ends| ends.placed.get(fence))
            .and_then(Placed::on)
            .into_iter()
            .flat_map(BTreeMap::keys)
            .filter_map(|network| Some((network, reading.networks.get(network)?))),
    );
    Some(networks.into_values().collect::<Vec<_>>()).filter(|networks| !networks.is_empty())
}

/// The name of each service the fence `fence` shares a network with as any of `ends` places
/// them, and of each service running inside one of theirs.
fn named(fence: &str, ends: &[&Topology]) -> String {
    ends.iter()
        .flat_map(|topology| beside(fence, topology))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>()
        .join(",")
}

/// Each service the fence `fence` shares a network with as `topology` places them, and each
/// running inside one of theirs.
fn beside<'t>(fence: &str, topology: &'t Topology) -> BTreeSet<&'t str> {
    let joined = topology
        .placed
        .get(fence)
        .and_then(Placed::on)
        .cloned()
        .unwrap_or_default();
    let beside: BTreeSet<&str> = topology
        .placed
        .iter()
        .filter(|(id, placed)| {
            *id != fence
                && placed
                    .on()
                    .is_some_and(|on| on.keys().any(|network| joined.contains_key(network)))
        })
        .map(|(id, _)| id.as_str())
        .collect();
    let inside = topology.placed.keys().map(String::as_str).filter(|id| {
        topology
            .namespace(id)
            .is_some_and(|root| beside.contains(root))
    });
    beside.iter().copied().chain(inside).collect()
}

/// The environment a fence holding to `rules` is handed: the host's addresses its rules do
/// not refuse by a range already, and, where it holds its service inside the stack, the subnet and gateway of each of `networks` and
/// `names`, with the host's addresses inside those networks alone, since its rules refuse
/// every address outside them.
fn handed(
    rules: Rules,
    reading: &Reading<'_>,
    networks: Option<&[&crate::fence::Answered]>,
    names: &str,
) -> BTreeMap<String, Value> {
    let inside = networks.filter(|_| rules == Rules::Inward);
    let host = inside.map_or_else(
        || crate::fence::outside(reading.host),
        |networks| crate::fence::barred(reading.host, networks),
    );
    let mut handed = BTreeMap::from([(
        crate::fence::HOST_ADDRESSES.to_owned(),
        Value::Constant(Constant::Text(crate::fence::addresses(&host))),
    )]);
    if let Some(networks) = inside {
        handed.insert(
            crate::fence::NETWORKS.to_owned(),
            Value::Constant(Constant::Text(crate::fence::networks(
                networks.iter().copied(),
            ))),
        );
        handed.insert(
            crate::fence::NAMES.to_owned(),
            Value::Constant(Constant::Text(names.to_owned())),
        );
    }
    handed
}
