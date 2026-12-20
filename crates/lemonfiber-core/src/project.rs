//! The one Compose project lemonfiber generates: every bundled stack service and every
//! installed plugin's service, each written from the one container model and placed on
//! the networks [`crate::topology`] derives.
//!
//! A pure function of the stack's manifest, the plugin register, the operator's filler
//! choices and what [`Reading`] answers. Nothing here touches the disk or the engine.

pub(crate) mod document;
mod egressing;
pub mod entry;
mod fencing;
mod fronting;
mod inputs;
pub mod overlay;
mod profiled;
mod proxying;

use std::collections::BTreeMap;
use std::net::IpAddr;
use std::path::PathBuf;

use lemonfiber_manifest::container::{Shape, UrlOf, UserMode, Value};
use lemonfiber_manifest::{Manifest, Service};

use crate::config::storage::Export;
use crate::egress::Unegressed;
use crate::fence::Unfenced;
use crate::model::MovedReport;
use crate::plugin::{self, Installed};
use crate::topology::{Placed, Topology};
use crate::wiring::Chosen;
use document::{Document, Services};
use entry::{configuration, entry, literal, ports, Unit, Values};
pub(crate) use inputs::filler as placed_at;
use inputs::Inputs;
pub(crate) use inputs::{declared, moved_in_place, moving, pass_taken, written, written_trusting};
use profiled::{replaced_by, started_together, waiting_for};

/// The file the project is written to, beneath the project directory.
pub const FILE: &str = "compose.generated.yml";

/// The profile a service held back until the operator gives what it needs to start is
/// written under: one no start activates, and no form or plugin can be named.
pub const WAITING: &str = "lemonfiber.waiting";

/// Every refusal a start answers with for a service held back under [`WAITING`]: one it
/// names.
pub const REFUSALS: [crate::error::Code; 1] = [crate::error::codes::stack::SERVICE_WAITING];

/// The profile a part a choice of filler replaced is written under, its configuration and
/// data kept where they are: one no start activates, and no form or plugin can be named.
pub const REPLACED: &str = "lemonfiber.replaced";

/// The profile a fenced service no fence can be written for is held under: one no start
/// activates, and no form or plugin can be named.
pub const UNFENCED: &str = "lemonfiber.unfenced";

/// The profile a service declaring egress no egress can be written for is held under: one
/// no start activates, and no form or plugin can be named.
pub const UNEGRESSED: &str = "lemonfiber.unegressed";

/// The file each service's label naming the digest of its entry is written to, beneath the
/// project directory, layered over the project by every start.
pub const LABELS: &str = "compose.labels.yml";

/// What the project's values are read from beyond the manifest and the register.
pub struct Reading<'a> {
    /// The operator's value for the named setting, where one is recorded.
    pub setting: &'a dyn Fn(&str) -> Option<String>,
    /// The named service's secrets file, where it names a secret and has somewhere to keep one.
    pub secrets_file: &'a dyn Fn(&str) -> Option<PathBuf>,
    /// The group that owns the host's render devices, where the host has them.
    pub render_group: Option<u32>,
    /// The NFS export the library is kept on, where it is kept on one.
    pub nfs: Option<&'a Export>,
    /// Where standing beside an existing setup moved each service's published port.
    pub moved: &'a [MovedReport],
    /// The project's name, which Compose labels everything it makes for it with.
    pub name: &'a str,
    /// The operator's value for a variable of their environment file, where one is
    /// written: who the services run as, the time zone, where the library is kept and
    /// the interface the household tier is published on. Never a secret.
    pub operator: &'a dyn Fn(&str) -> Option<String>,
    /// The image the pass service runs, pinned by its digest, where one is pinned for this release.
    pub pass: Option<&'a str>,
    /// Whether a secret, by its name in the secret store, holds a value.
    pub held: &'a dyn Fn(&str) -> bool,
    /// The image a fence runs, pinned by its digest, where this build's bundle pins one.
    pub fence: Option<&'a str>,
    /// The image an egress runs, pinned by its digest, where this build's bundle pins one.
    pub egress: Option<&'a str>,
    /// The addresses of the engine's host, as the engine last answered them.
    pub host: &'a [IpAddr],
    /// Each network of the project, by declared name, as the engine last answered it.
    pub networks: &'a BTreeMap<String, crate::fence::Answered>,
    /// Whether the engine's containers held the rules a fence installs, as the engine
    /// last answered.
    pub nftables: bool,
    /// The user and group owning the stack directory, root's handed to the fallback user,
    /// where that owner can be read.
    pub owner: Option<(u32, u32)>,
}

/// No network answered by the engine.
static NO_NETWORKS: BTreeMap<String, crate::fence::Answered> = BTreeMap::new();

impl Reading<'_> {
    /// Nothing recorded, no secrets file, no render devices, the library on this machine,
    /// nothing moved and the project named for the product.
    #[must_use]
    pub const fn bare() -> Reading<'static> {
        Reading {
            setting: &|_| None,
            secrets_file: &|_| None,
            render_group: None,
            nfs: None,
            moved: &[],
            name: crate::PRODUCT,
            operator: &|_| None,
            pass: None,
            held: &|_| false,
            fence: None,
            egress: None,
            host: &[],
            networks: &NO_NETWORKS,
            nftables: false,
            owner: None,
        }
    }
}

/// The generated project: its text and the networks it places every service on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    /// The document, as written.
    pub text: String,
    /// Every network and every service's place on them.
    pub topology: Topology,
    /// Each fenced service no fence can be written for, held back under [`UNFENCED`], and
    /// why.
    pub unfenced: Vec<(String, Unfenced)>,
    /// Each service declaring egress no egress can be written for, held back under
    /// [`UNEGRESSED`], and why.
    pub unegressed: Vec<(String, Unegressed)>,
    /// Each service taking `render` written without the host's render devices, because the
    /// engine's host answered no group owning them.
    pub unrendered: Vec<String>,
    /// The way out of the machine handed to each service an egress is written beside, by id.
    pub routes_out: BTreeMap<String, crate::ports::service::RouteOut>,
    /// Each service held back under [`WAITING`]: one waiting for what only the operator
    /// gives, one a proof its plugin owes is asked of, and each placed inside either.
    pub waiting: Vec<String>,
}

/// Each service of `manifest`'s and `installed`'s held back under [`WAITING`], as
/// `reading` and `topology` settle it: each waiting for a value only the operator gives,
/// each a proof its plugin still owes is asked of, which is started only by the act that
/// asks that proof and kept from every other start until it holds, and each placed inside
/// either.
fn waiting(
    manifest: &Manifest,
    installed: &[Installed],
    reading: &Reading<'_>,
    topology: &Topology,
) -> Vec<String> {
    let owing = installed
        .iter()
        .flat_map(Installed::owing)
        .map(|service| crate::model::Waiting {
            service,
            wants: Vec::new(),
        });
    let valued =
        crate::settings::held_back(manifest, installed, reading.setting, reading.held, topology);
    crate::settings::waiting::through(valued.into_iter().chain(owing).collect(), topology)
        .into_iter()
        .map(|held| held.service)
        .collect()
}

/// The project `manifest`'s services and `installed`'s come to, wired as `chosen`
/// settles them.
#[must_use]
pub fn generated(
    manifest: &Manifest,
    installed: &[Installed],
    chosen: &Chosen,
    reading: &Reading<'_>,
) -> Project {
    let inputs = inputs::read(manifest, installed, chosen, reading.pass.is_some());
    let topology = inputs.topology();
    let waiting = waiting(manifest, installed, reading, &topology);
    let replaced = crate::wiring::replaced(manifest, installed, chosen);
    let fencing = fencing::Fencing::of(&inputs, &topology, reading);
    let egressing = egressing::Egressing::of(&inputs, reading);
    let placed = |id: &str| {
        egressing
            .placed(id)
            .unwrap_or_else(|| fencing.placed(id, &topology))
    };
    let address =
        |service: &str, url: &UrlOf| address(manifest, installed, &inputs, &topology, service, url);
    let values = Values {
        setting: reading.setting,
        address: &address,
        render_group: reading.render_group,
        nfs: reading.nfs,
        operator: reading.operator,
        owner: reading.owner,
    };
    let proxying = proxying::Proxying::of((manifest, installed, chosen), reading.setting);
    let mut units: Vec<Unit<'_>> = every_unit(manifest, installed, &inputs, &topology, reading)
        .into_iter()
        .map(|unit| match &proxying {
            Some(proxying) => proxying.published(unit),
            None => unit,
        })
        .map(|unit| beside(unit, reading.moved))
        .map(|unit| waiting_for(unit, &waiting))
        .map(|unit| replaced_by(unit, &replaced))
        .map(|unit| fencing.held_back(unit))
        .map(|unit| egressing.held_back(unit))
        .collect();
    let fences = fencing.units(&units);
    let egresses = egressing.units(&units);
    units.extend(fences);
    units.extend(egresses);
    egressing.carry(&mut units);
    started_together(&mut units);
    let mut hosted: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for unit in &units {
        if let Some(Placed::Inside(host)) = topology.placed.get(unit.id) {
            hosted
                .entry(literal(host))
                .or_default()
                .extend(ports(unit, &values));
        }
    }
    let mut inside: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for unit in &units {
        if let Placed::Inside(host) = placed(unit.id) {
            inside.entry(host).or_default().push(unit.id.to_owned());
        }
    }
    let fronting = fronting::Fronting::of(
        (manifest, installed, chosen),
        reading.setting,
        &topology,
        &placed,
    );
    let entries: Vec<(String, _)> = units
        .iter()
        .map(|unit| {
            let placed = placed(unit.id);
            let id = literal(unit.id);
            let mut written = entry(unit, &placed, &values);
            written.ports.extend(hosted.remove(&id).unwrap_or_default());
            written.answer_for(inside.get(unit.id).map_or(&[], Vec::as_slice));
            if let Some(fronting) = &fronting {
                fronting.written(unit, &mut written);
            }
            (id, written)
        })
        .collect();
    let taken = units.iter().any(|unit| unit.library.mounted());
    let unrendered = unrendered(&units, reading);
    let document = Document {
        name: literal(reading.name),
        services: Services(entries),
        networks: document::networks(&topology, reading.name),
        volumes: document::library(reading.nfs, taken),
    };
    Project {
        text: document::yaml(&document),
        routes_out: egressing.routes(&topology, &placed, &fronting::resolving(fronting)),
        topology,
        unfenced: fencing.unfenced(),
        unegressed: egressing.unegressed(),
        unrendered,
        waiting,
    }
}

/// Every service the project writes before the fence or egress written beside any: the
/// stack's, each installed plugin's, and the pass service where it runs.
fn every_unit<'a>(
    manifest: &'a Manifest,
    installed: &'a [Installed],
    inputs: &Inputs,
    topology: &Topology,
    reading: &Reading<'_>,
) -> Vec<Unit<'a>> {
    inputs::written(manifest, installed)
        .map(|service| stack_unit(service, reading))
        .chain(installed.iter().flat_map(|one| {
            let secrets = plugin::Reading {
                setting: reading.setting,
                secrets_file: reading.secrets_file,
                ..plugin::Reading::bare()
            };
            one.services
                .iter()
                .map(move |placed| plugin::unit(one, placed, &secrets))
        }))
        .chain(pass_unit(
            manifest,
            installed,
            inputs,
            topology,
            reading.pass,
        ))
        .collect()
}

/// Each of `units` taking `render` written without the host's render devices, because
/// `reading` answers no group owning them.
fn unrendered(units: &[Unit<'_>], reading: &Reading<'_>) -> Vec<String> {
    units
        .iter()
        .filter(|unit| reading.render_group.is_none() && unit.shape == Some(Shape::Render))
        .map(|unit| unit.id.to_owned())
        .collect()
}

impl Installed {
    /// The entries the project writes for this plugin's services beside the stack this build
    /// carries, with every value read as `reading` answers it: what installing it adds to the
    /// project.
    #[must_use]
    pub fn project_entries(&self, reading: &Reading<'_>) -> String {
        let ours: Vec<&str> = self
            .services
            .iter()
            .map(|placed| placed.service.as_str())
            .collect();
        Manifest::from_toml(lemonfiber_bundled::STACK)
            .map(|manifest| {
                let project = generated(
                    &manifest,
                    std::slice::from_ref(self),
                    &Chosen::read(None),
                    reading,
                );
                document::sliced(&project.text, &ours)
            })
            .unwrap_or_default()
    }
}

/// The networks `manifest`'s services and `installed`'s are placed on, wired as `chosen`
/// settles them, with the pass service beside the guard where `pass` is pinned.
#[must_use]
pub fn topology(
    manifest: &Manifest,
    installed: &[Installed],
    chosen: &Chosen,
    pass: bool,
) -> Topology {
    inputs::read(manifest, installed, chosen, pass).topology()
}

/// The profiles of the services that `services` run inside, which have to be active for
/// Compose to start them: the one exception to a service starting only with its own.
#[must_use]
pub fn hosting(
    manifest: &Manifest,
    installed: &[Installed],
    topology: &Topology,
    services: &[String],
) -> std::collections::BTreeSet<String> {
    services
        .iter()
        .filter_map(|service| match topology.placed.get(service) {
            Some(Placed::Inside(host)) => Some(host),
            _ => None,
        })
        .filter_map(|host| profile_of(manifest, installed, host))
        .collect()
}

/// The profile the named service starts with: its own where the stack declares it, and
/// the one its plugin's services sit in where a plugin brings it.
pub(crate) fn profile_of(manifest: &Manifest, installed: &[Installed], id: &str) -> Option<String> {
    manifest
        .services
        .iter()
        .find(|service| service.id == id)
        .map(|service| service.profile.clone())
        .or_else(|| {
            installed
                .iter()
                .find(|one| one.services.iter().any(|placed| placed.service == id))
                .map(plugin::profile_of)
        })
}

/// Nothing in the environment of the pass service, which reads only its own files.
static UNSET: BTreeMap<String, Value> = BTreeMap::new();

/// The pass service, running `image` with the guard's profile at its address on the
/// network it shares with the guard, where an image is pinned and a guard is filled.
fn pass_unit<'a>(
    manifest: &Manifest,
    installed: &[Installed],
    inputs: &Inputs,
    topology: &Topology,
    image: Option<&str>,
) -> Option<Unit<'a>> {
    let image = image.filter(|_| inputs.pass)?;
    let at = topology.pass()?;
    let profile = profile_of(manifest, installed, inputs.guard.as_deref()?)?;
    Some(Unit {
        id: crate::pass::SERVICE,
        profile,
        image: literal(image),
        published: Vec::new(),
        contract: None,
        exporter: None,
        library: crate::project::entry::Library::Apart,
        config_path: Some(crate::pass::CONFIGURATION),
        config_ro: true,
        mounts: &[],
        shares: None,
        rehearses: None,
        tmpfs: &[],
        env: &UNSET,
        user: UserMode::Uid,
        posture: lemonfiber_manifest::container::Posture::Confined,
        mem_limit_mib: Some(crate::pass::MEMORY_MIB),
        processes: crate::project::entry::PROCESSES,
        shape: None,
        secrets_file: None,
        command: crate::pass::command(at),
        checked: None,
        waits: Vec::new(),
        dns_search: &[],
        hostname: None,
        granted: &[],
        reaches_host: false,
        schedule: None,
        carried: None,
    })
}

/// Whether a journalled change is a write of the project.
pub(crate) fn is_written(change: &crate::journal::Change) -> bool {
    match &change.kind {
        crate::journal::Kind::Rewritten { path, .. } | crate::journal::Kind::Made { path } => {
            std::path::Path::new(path).file_name() == Some(std::ffi::OsStr::new(FILE))
        }
        _ => false,
    }
}

/// `unit`, published where standing beside moved it rather than where it would be.
fn beside<'a>(unit: Unit<'a>, moved: &[MovedReport]) -> Unit<'a> {
    let published = unit
        .published
        .iter()
        .map(|&(tier, host, inside)| {
            let to = moved
                .iter()
                .find(|one| one.service == unit.id && one.from == host)
                .map_or(host, |one| one.to);
            (tier, to, inside)
        })
        .collect();
    Unit { published, ..unit }
}

/// A stack service as its entry needs it, with its own secrets file where it names a
/// secret.
fn stack_unit<'a>(service: &'a Service, reading: &Reading<'_>) -> Unit<'a> {
    let image = literal(&service.reference());
    let published = entry::stack_published(service);
    Unit {
        id: &service.id,
        profile: service.profile.clone(),
        image,
        published,
        contract: None,
        exporter: service.metrics.as_ref().map(|metrics| metrics.port),
        library: entry::Library::declared(service.takes_data, service.data_ro),
        config_path: Some(configuration(
            service.config_path.as_deref().unwrap_or_default(),
        )),
        config_ro: service.config_ro,
        mounts: &service.mount,
        shares: None,
        rehearses: None,
        tmpfs: &service.tmpfs,
        env: &service.env,
        user: UserMode::of(service.user_mode.as_ref(), false, service.posture),
        posture: service.posture,
        mem_limit_mib: service.mem_limit_mib,
        processes: crate::project::entry::PROCESSES,
        shape: service.shape,
        secrets_file: names_a_secret(&service.env)
            .then(|| (reading.secrets_file)(&service.id))
            .flatten(),
        command: service.args.clone().unwrap_or_default(),
        checked: service
            .health
            .as_ref()
            .and_then(|health| health.checking().checked()),
        waits: Vec::new(),
        dns_search: &[],
        hostname: service.container_hostname.as_deref(),
        granted: &[],
        reaches_host: false,
        schedule: service.schedule.as_ref(),
        carried: None,
    }
}

/// Whether an environment names a secret, which is written to the service's own file.
pub(crate) fn names_a_secret(env: &BTreeMap<String, Value>) -> bool {
    env.values().any(|value| matches!(value, Value::Secret(_)))
}

/// The address `service`'s ask for `url` reaches, where it settles on one service: the
/// host that service's network is held by, at the port it listens on.
fn address(
    manifest: &Manifest,
    installed: &[Installed],
    inputs: &Inputs,
    topology: &Topology,
    service: &str,
    url: &UrlOf,
) -> Option<String> {
    let candidates: Vec<&str> = inputs
        .asks
        .iter()
        .filter(|ask| {
            ask.asker == service && ask.capability == url.url_of && ask.files == url.files
        })
        .map(|ask| ask.reached.as_str())
        .collect();
    let [reached] = candidates.as_slice() else {
        return None;
    };
    let port = listening(manifest, installed, reached)?;
    let host = match topology.placed.get(*reached) {
        Some(Placed::Inside(host)) => host.clone(),
        _ => (*reached).to_owned(),
    };
    Some(format!("http://{host}:{port}"))
}

/// The port the named service answers on inside the project's networks.
fn listening(manifest: &Manifest, installed: &[Installed], id: &str) -> Option<u16> {
    let bundled = manifest
        .services
        .iter()
        .find(|service| service.id == id)
        .map(|service| service.listens.or(service.port));
    let brought = || {
        installed
            .iter()
            .flat_map(|one| &one.services)
            .find(|placed| placed.service == id)
            .map(|placed| placed.listens.or_else(|| placed.published()))
    };
    bundled.or_else(brought).flatten()
}

#[cfg(test)]
mod tests;
