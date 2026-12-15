//! One service's Compose entry, from the one container model every service is written
//! from: a bundled stack service and a plugin's service alike.
//!
//! Every value a manifest supplied is written so Compose substitutes nothing in it; the
//! variables written here are the only substitutions an entry carries.

use std::collections::BTreeMap;
use std::path::PathBuf;

use lemonfiber_manifest::container::choices;
use lemonfiber_manifest::container::{Mount, Posture, Shape, UrlOf, UserMode, Value};
use serde::Serialize;

use crate::config::storage::Export;
use crate::config::{DEFAULT_ZONE, LAN_BIND_KEY, ZONE_KEY};
use crate::topology::Placed;
use joined::Joined;

mod joined;
mod mounting;
mod running_as;

pub use mounting::Library;
pub(crate) use mounting::{configuration, mounts, tmpfs};
pub(crate) use running_as::{operated_ids, OperatedIds};

/// What a service's `network_mode` starts with where it runs inside another's network.
pub(crate) const INSIDE: &str = "service:";

/// Where the library is kept while the operator's environment file names nowhere.
pub(crate) const LIBRARY: &str = "./data";

/// The volume the library is mounted from where it is kept on an NFS export.
pub(crate) const LIBRARY_VOLUME: &str = "data";

/// Where the library lands inside every container that takes it.
pub(crate) const LIBRARY_TARGET: &str = "/data";

/// The uid and gid written in place of root's, and where neither the operator's environment
/// file nor the stack directory's owner names one.
pub(crate) const OPERATOR_FALLBACK: u32 = 1000;

/// What the engine resolves to this machine from inside a container.
const HOST_GATEWAY: &str = "host-gateway";

/// What brings a container back after it stops for any reason but being taken down.
const RESTART: &str = "unless-stopped";

/// What a run-and-exit service is given in place of a restart policy: none.
const RUN_TO_COMPLETION: &str = "no";

/// How many containers of a run-and-exit service the stack starts: none, since each run
/// starts its own.
const NOT_KEPT: u8 = 0;

/// The interface a household port is published on while the operator's environment file
/// narrows it to none.
pub(crate) const HOUSEHOLD: &str = "0.0.0.0";

/// The interface an operator surface, an adapter's contracts and, beside the one address
/// the household tier is narrowed to, each household port are published on.
pub(crate) const LOOPBACK: &str = "127.0.0.1";

/// What the container may not do once it has started: gain a privilege.
pub(crate) const SECURITY: [&str; 1] = ["no-new-privileges:true"];

/// Every kernel capability, all of which are dropped before any is given back.
pub(crate) const DROPPED: [&str; 1] = ["ALL"];

/// The capabilities a standard container is given back: what an image that starts as
/// root needs to give its files to the operator, become them and signal its processes.
pub(crate) const KEPT: [&str; 6] = [
    "CHOWN",
    "DAC_OVERRIDE",
    "FOWNER",
    "SETGID",
    "SETUID",
    "KILL",
];

/// How many processes a container may hold at once.
pub(crate) const PROCESSES: u32 = 1024;

/// The network a service on no network of its own is held to: none at all.
const NO_NETWORK: &str = "none";

/// The condition a service running inside another's network waits for.
const HEALTHY: &str = "service_healthy";

/// The directory beneath the project holding each service's own configuration, the one
/// every entry mounts `./config/<service>` from.
pub(crate) const CONFIGURATION_TREE: &str = "config";

/// Where each service's own mount tree is kept, beneath the project and apart from its
/// configuration directory.
pub(crate) const MOUNT_TREE: &str = "mounts";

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

/// One service, as its entry needs it, whichever manifest declared it.
pub struct Unit<'a> {
    /// Its id, which is its container's name in the project.
    pub id: &'a str,
    /// The Compose profile it sits in.
    pub profile: String,
    /// The image it runs, pinned.
    pub image: String,
    /// Where it is published, and on which interface: the first port and each further one.
    pub published: Vec<(Tier, u16, u16)>,
    /// An adapter's contract port, published on loopback at a port the engine chooses.
    pub contract: Option<u16>,
    /// How the library is mounted for it.
    pub library: Library,
    /// Where inside the container its configuration directory lands, where it is given one:
    /// every service is, and a fence, which reads nothing but its environment, is not.
    pub config_path: Option<&'a str>,
    /// Whether its configuration directory is read-only.
    pub config_ro: bool,
    /// Its further mounts.
    pub mounts: &'a [Mount],
    /// The service of its own plugin whose whole configuration directory it shares, and
    /// where that lands inside it.
    pub shares: Option<(&'a str, &'a str)>,
    /// The sibling of its own plugin it configures as its upstream's rehearsal instance,
    /// and where that sibling's whole configuration directory lands inside it.
    pub rehearses: Option<(&'a str, &'a str)>,
    /// Its scratch paths in memory.
    pub tmpfs: &'a [String],
    /// Its environment as the manifest declares it.
    pub env: &'a BTreeMap<String, Value>,
    /// Who it runs as.
    pub user: UserMode,
    /// How tightly it is held.
    pub posture: Posture,
    /// Its memory ceiling, in MiB.
    pub mem_limit_mib: Option<u32>,
    /// How many processes it may hold at once.
    pub processes: u32,
    /// Its privileged shape.
    pub shape: Option<Shape>,
    /// Its own secrets file, where it names a secret and has one.
    pub secrets_file: Option<PathBuf>,
    /// The arguments its image's program is run with, where not the image's own.
    pub command: Vec<String>,
    /// The DNS search domains it is written with, where not the engine's host's.
    pub dns_search: &'static [&'static str],
    /// The name its container knows itself by, where not the engine's own.
    pub hostname: Option<&'a str>,
    /// The capabilities it alone is given back, whatever its posture: a fence's, and none
    /// for any other service.
    pub granted: &'static [&'static str],
    /// Whether it reaches this machine by the name containers do: an adapter telling the core
    /// what happened does, and nothing else.
    pub reaches_host: bool,
    /// When it runs, where it runs to completion on a schedule rather than for good.
    pub schedule: Option<&'a lemonfiber_manifest::schedule::Schedule>,
    /// How it reaches outside the machine, where an egress is written beside it.
    pub carried: Option<Carried>,
}

/// How a service declaring egress reaches outside the machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Carried {
    /// The egress it is carried through.
    pub through: String,
    /// Every other service of the stack, which it reaches without the egress.
    pub beside: Vec<String>,
}

/// What an entry's values are read from beyond its unit.
pub struct Values<'a> {
    /// The operator's value for the named setting, where one is recorded.
    pub setting: &'a dyn Fn(&str) -> Option<String>,
    /// The address the named service's ask reaches, where something fills it.
    pub address: &'a dyn Fn(&str, &UrlOf) -> Option<String>,
    /// The group that owns the host's render devices, where the host has them.
    pub render_group: Option<u32>,
    /// The NFS export the library is kept on, where it is kept on one.
    pub nfs: Option<&'a Export>,
    /// The operator's value for a variable of their environment file, where one is
    /// written.
    pub operator: &'a dyn Fn(&str) -> Option<String>,
    /// The user and group owning the stack directory, root's handed to the fallback user,
    /// where that owner can be read.
    pub owner: Option<(u32, u32)>,
}

/// One service's entry, and the whole of what one can carry.
#[derive(Serialize)]
pub struct Entry {
    /// The image, pinned.
    image: String,
    /// Its profile.
    profiles: Vec<String>,
    /// What brings it back.
    restart: &'static str,
    /// How many containers of it the stack starts, where not one.
    #[serde(skip_serializing_if = "Option::is_none")]
    scale: Option<u8>,
    /// Who it runs as, where not the image's choice.
    #[serde(skip_serializing_if = "Option::is_none")]
    user: Option<String>,
    /// The name its container knows itself by, where not the engine's own.
    #[serde(skip_serializing_if = "Option::is_none")]
    hostname: Option<String>,
    /// The names it resolves to this machine.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    extra_hosts: Vec<String>,
    /// The arguments its image's program is run with, where not the image's own.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    command: Vec<String>,
    /// The DNS search domains it is written with, where not the engine's host's.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    dns_search: Vec<String>,
    /// Its environment.
    environment: BTreeMap<String, String>,
    /// Its own secrets file, where it names a secret.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    env_file: Vec<String>,
    /// Where it is published.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) ports: Vec<String>,
    /// The library where it asked for it, its own directory and what lies inside it.
    volumes: Vec<String>,
    /// Its scratch paths in memory.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tmpfs: Vec<String>,
    /// The networks it joins.
    #[serde(skip_serializing_if = "Joined::is_empty")]
    networks: Joined,
    /// The network it runs inside instead of its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    network_mode: Option<String>,
    /// The service it waits on, where it runs inside one.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    depends_on: BTreeMap<String, Waiting>,
    /// Its labels.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    labels: BTreeMap<String, String>,
    /// What it may not gain once started.
    security_opt: [&'static str; 1],
    /// The capabilities it starts without.
    cap_drop: [&'static str; 1],
    /// The capabilities it is given back, and those its shape adds.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    cap_add: Vec<&'static str>,
    /// The devices its shape adds.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    devices: Vec<String>,
    /// The groups its shape adds.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    group_add: Vec<String>,
    /// How many processes it may hold.
    pids_limit: u32,
    /// Whether its root filesystem is read-only.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    read_only: bool,
    /// Its memory ceiling.
    #[serde(skip_serializing_if = "Option::is_none")]
    mem_limit: Option<String>,
}

impl Entry {
    /// Answer on each network it joins to the ids of the services running inside its
    /// network as well as to its own, so whatever reaches those services by name reaches
    /// them through it.
    pub(crate) fn answer_for(&mut self, inside: &[String]) {
        self.networks.answer_for(inside);
    }

    /// Answer on the network `network`, where it joins it, to each of `hosts` as well, so
    /// whatever on that network resolves them reaches it.
    pub(crate) fn answer_as(&mut self, network: &str, hosts: &[&str]) {
        self.networks.answer_as(network, hosts);
    }

    /// Hold `name` in its environment at `value`.
    pub(crate) fn hold(&mut self, name: &str, value: &str) {
        self.environment.insert(name.to_owned(), literal(value));
    }
}

/// What a service waits for in the one it depends on.
#[derive(Serialize)]
struct Waiting {
    /// The state it waits for.
    condition: &'static str,
    /// Whether it is restarted whenever the one it waits on is, so it never runs in a
    /// network that went away under it.
    restart: bool,
}

/// One service's entry, placed as `placed` says.
///
/// A service placed inside another's network publishes nothing of its own: whatever it
/// publishes is written on the entry of the service whose network it shares.
#[must_use]
pub fn entry(unit: &Unit<'_>, placed: &Placed, values: &Values<'_>) -> Entry {
    let confined = unit.posture == Posture::Confined;
    let (render_devices, render_groups) = rendered(unit.shape, values.render_group);
    let (networks, network_mode, depends_on) = match placed {
        Placed::On(on) => (on.clone(), None, BTreeMap::new()),
        Placed::Inside(host) => (
            BTreeMap::new(),
            Some(format!("{INSIDE}{}", literal(host))),
            std::iter::once((
                literal(host),
                Waiting {
                    condition: HEALTHY,
                    restart: true,
                },
            ))
            .collect(),
        ),
        Placed::Nowhere => (
            BTreeMap::new(),
            Some(NO_NETWORK.to_owned()),
            BTreeMap::new(),
        ),
    };
    Entry {
        image: unit.image.clone(),
        profiles: vec![unit.profile.clone()],
        restart: if unit.schedule.is_some() {
            RUN_TO_COMPLETION
        } else {
            RESTART
        },
        scale: unit.schedule.map(|_| NOT_KEPT),
        user: (unit.user == UserMode::Uid).then(|| {
            let (uid, gid) = ids(unit, values);
            format!("{uid}:{gid}")
        }),
        hostname: unit.hostname.map(literal),
        extra_hosts: unit
            .reaches_host
            .then(|| format!("{}:{HOST_GATEWAY}", crate::notify::events::HOST))
            .into_iter()
            .collect(),
        command: unit.command.iter().map(|word| literal(word)).collect(),
        dns_search: unit
            .dns_search
            .iter()
            .map(|domain| literal(domain))
            .collect(),
        environment: environment(unit, values),
        env_file: unit
            .secrets_file
            .iter()
            .map(|path| literal(&path.display().to_string()))
            .collect(),
        ports: if matches!(placed, Placed::On(_)) {
            ports(unit, values)
        } else {
            Vec::new()
        },
        volumes: mounting::volumes(unit, values),
        tmpfs: tmpfs(unit.tmpfs, unit.library.mounted())
            .map(|path| literal(path))
            .collect(),
        networks: Joined::on(networks),
        network_mode,
        depends_on,
        labels: BTreeMap::new(),
        security_opt: SECURITY,
        cap_drop: DROPPED,
        cap_add: if confined {
            unit.granted.to_vec()
        } else {
            KEPT.into_iter()
                .chain(granted(unit.shape))
                .chain(unit.granted.iter().copied())
                .collect()
        },
        devices: passed(unit.shape).chain(render_devices).collect(),
        group_add: render_groups,
        pids_limit: unit.processes,
        read_only: confined,
        mem_limit: unit.mem_limit_mib.map(|mib| format!("{mib}m")),
    }
}

/// The kernel capabilities `shape` adds to the ones every service that is not confined
/// keeps.
pub(crate) fn granted(shape: Option<Shape>) -> impl Iterator<Item = &'static str> {
    shape
        .into_iter()
        .flat_map(|shape| shape.grants().iter().copied())
}

/// Each device `shape` passes in that needs nothing of the host beside the device, as
/// `host:container`: every one but the render devices, which wait on the host's render
/// group.
pub(crate) fn passed(shape: Option<Shape>) -> impl Iterator<Item = String> {
    shape
        .filter(|shape| *shape != Shape::Render)
        .into_iter()
        .flat_map(|shape| shape.devices().iter())
        .map(|device| format!("{device}:{device}"))
}

/// The render devices and group, where the shape asks for them and the host has them.
fn rendered(shape: Option<Shape>, group: Option<u32>) -> (Vec<String>, Vec<String>) {
    match (shape, group) {
        (Some(Shape::Render), Some(group)) => (
            Shape::Render
                .devices()
                .iter()
                .map(|device| format!("{device}:{device}"))
                .collect(),
            vec![group.to_string()],
        ),
        _ => (Vec::new(), Vec::new()),
    }
}

/// Its environment: every variable the manifest declares that has a value to write, then
/// the time zone, the operator's pair where it asks for it, and the proxy it is carried
/// through where it declares egress, none of which a manifest overrides.
fn environment(unit: &Unit<'_>, values: &Values<'_>) -> BTreeMap<String, String> {
    let mut written: BTreeMap<String, String> = unit
        .env
        .iter()
        .filter_map(|(name, value)| {
            let text = valued(unit, value, values)?;
            Some((name.clone(), literal(&text)))
        })
        .collect();
    written.insert(
        ZONE_KEY.to_owned(),
        operated(values, ZONE_KEY, DEFAULT_ZONE),
    );
    if let Some(variables) = unit.user.ids_in() {
        let (uid, gid) = ids(unit, values);
        written.insert(variables.uid_env.clone(), uid);
        written.insert(variables.gid_env.clone(), gid);
    }
    if let Some(carried) = &unit.carried {
        written.insert(
            crate::egress::PROXY.to_owned(),
            literal(&crate::egress::proxy(&carried.through)),
        );
        written.insert(
            crate::egress::BYPASS.to_owned(),
            literal(&crate::egress::bypass(&carried.beside)),
        );
    }
    written
}

/// The uid and gid `unit` runs as: the stack directory's owner for a service that speaks
/// a contract, and for any other the operator's `PUID` and `PGID`, each falling back to
/// that owner; the fallback user's where the owner cannot be read.
fn ids(unit: &Unit<'_>, values: &Values<'_>) -> (String, String) {
    let (uid, gid) = if unit.contract.is_some() {
        values
            .owner
            .unwrap_or((OPERATOR_FALLBACK, OPERATOR_FALLBACK))
    } else {
        let operated = operated_ids(values.operator, values.owner);
        (operated.uid, operated.gid)
    };
    (literal(&uid.to_string()), literal(&gid.to_string()))
}

/// The operator's value for `key`, or `fallback` while their environment file names
/// none, as the document writes it.
fn operated(values: &Values<'_>, key: &str, fallback: &str) -> String {
    literal(
        &(values.operator)(key)
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| fallback.to_owned()),
    )
}

/// What one variable is written as, or nothing where it has no value to write: a secret,
/// an address nothing fills, or a setting whose needs the other settings leave unmet.
fn valued(unit: &Unit<'_>, value: &Value, values: &Values<'_>) -> Option<String> {
    match value {
        Value::Constant(constant) => Some(constant.text()),
        Value::Setting(setting) => {
            let held = |named: &str| {
                (values.setting)(named).or_else(|| choices::defaulted(unit.env, named))
            };
            choices::met(&setting.needs, &held).then(|| {
                (values.setting)(&setting.setting).unwrap_or_else(|| setting.default.text())
            })
        }
        Value::Url(url) => (values.address)(unit.id, url),
        Value::Secret(_) => None,
    }
}

/// Every port a stack service publishes, each on its tier, as the host's port and the one
/// it answers on inside its container: none for one declaring egress, which nothing of is
/// published on the host.
pub(super) fn stack_published(service: &lemonfiber_manifest::Service) -> Vec<(Tier, u16, u16)> {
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

/// Every port it publishes on its interface, a household port on loopback beside the one
/// address the household tier is narrowed to, then an adapter's contract port.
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
                .map(|listens| format!("{LOOPBACK}::{listens}")),
        )
        .collect()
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

/// A value Compose reads back as exactly itself.
#[must_use]
pub fn literal(text: &str) -> String {
    text.replace('$', "$$")
}
