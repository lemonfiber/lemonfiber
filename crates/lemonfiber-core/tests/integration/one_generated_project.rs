//! The one project lemonfiber generates from the stack it carries.
//!
//! Regenerate the golden file after an intended change:
//!
//! ```sh
//! LEMONFIBER_BLESS_GOLDEN=1 cargo test -p lemonfiber-core --test integration one_generated_project
//! ```
//!
//! Then read the diff.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::net::{IpAddr, Ipv4Addr};
use std::path::{Path, PathBuf};

use lemonfiber_core::fence::{Answered, expected};
use lemonfiber_core::plugin::Installed;
use lemonfiber_core::project::{Project, Reading, generated};
use lemonfiber_core::topology::Placed;
use lemonfiber_core::wiring::Chosen;
use lemonfiber_manifest::Manifest;
use lemonfiber_manifest::container::Posture;
use serde_norway::Value;

/// The stack this repository carries.
const STACK: &str = lemonfiber_bundled::STACK;

/// The image a fence runs, apart from the one this build pins, so a pin moving moves no
/// golden file.
const FENCE: &str = "ghcr.io/lemonfiber/fence:0.0.0@sha256:0000000000000000000000000000000000000000000000000000000000000000";

/// The address the engine's host answers with.
const HOST: [IpAddr; 1] = [IpAddr::V4(Ipv4Addr::new(203, 0, 113, 7))];

/// The carried stack, generated with `parts` installed and nothing recorded, on an engine
/// that answered everything a fence needs.
fn started(parts: &[Installed]) -> Project {
    let Ok(manifest) = Manifest::from_toml(STACK) else {
        unreachable!("the embedded stack parses; the manifest crate asserts it separately");
    };
    let written = |networks: &BTreeMap<String, Answered>| {
        generated(
            &manifest,
            parts,
            &Chosen::read(None),
            &Reading {
                fence: Some(FENCE),
                host: &HOST,
                networks,
                nftables: true,
                ..Reading::bare()
            },
        )
    };
    written(&expected(&written(&BTreeMap::new()).topology))
}

/// The carried stack, generated with nothing installed and nothing recorded.
fn shipped() -> Project {
    started(&[])
}

/// The carried stack, generated with every part the bundle installs installed.
fn installed() -> Project {
    started(&lemonfiber_testing::adapted::installed_parts())
}

/// The project's document, read back.
fn document(project: &Project) -> Value {
    serde_norway::from_str(&project.text).unwrap_or_default()
}

/// Every service entry of a document, by name.
fn services(document: &Value) -> Vec<(String, Value)> {
    document
        .get("services")
        .and_then(Value::as_mapping)
        .map(|mapping| {
            mapping
                .iter()
                .filter_map(|(name, entry)| Some((name.as_str()?.to_owned(), entry.clone())))
                .collect()
        })
        .unwrap_or_default()
}

/// The network names an entry joins.
fn joined(entry: &Value) -> Vec<String> {
    match entry.get("networks") {
        Some(Value::Sequence(names)) => names
            .iter()
            .filter_map(|name| name.as_str().map(str::to_owned))
            .collect(),
        Some(Value::Mapping(names)) => names
            .keys()
            .filter_map(|name| name.as_str().map(str::to_owned))
            .collect(),
        _ => Vec::new(),
    }
}

/// The golden files the project is held to, each with the part of it it holds: its name
/// and services, then its networks and volumes, apart so that neither file grows past
/// what one is allowed.
fn golden(project: &Project) -> [(PathBuf, String); 2] {
    let at = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    let (services, networks) = project.text.split_at(
        project
            .text
            .find("\nnetworks:")
            .map_or(project.text.len(), |at| at + 1),
    );
    [
        (at.join("project.yml"), services.to_owned()),
        (at.join("project.networks.yml"), networks.to_owned()),
    ]
}

#[test]
fn the_carried_stack_generates_its_golden_project() {
    for (path, text) in golden(&shipped()) {
        if std::env::var_os("LEMONFIBER_BLESS_GOLDEN").is_some() {
            let _ = fs::write(&path, &text);
            continue;
        }
        let recorded = fs::read_to_string(&path).unwrap_or_default();
        assert_eq!(
            recorded,
            text,
            "the generated project moved; if intended, bless {} and read the diff",
            path.display()
        );
    }
}

#[test]
fn generating_twice_writes_the_same_project() {
    assert_eq!(shipped(), shipped());
}

#[test]
fn no_entry_falls_back_on_the_implicit_default_network() {
    let document = document(&shipped());
    let services = services(&document);
    assert!(!services.is_empty(), "the carried stack writes services");
    for (name, entry) in services {
        assert!(
            entry.get("networks").is_some() || entry.get("network_mode").is_some(),
            "{name} names neither its networks nor a network mode, so Compose would put it on `default`"
        );
        assert!(
            !joined(&entry).iter().any(|network| network == "default"),
            "{name} joins `default`"
        );
    }
}

#[test]
fn every_network_an_entry_joins_is_declared() {
    let document = document(&shipped());
    let declared: BTreeSet<String> = document
        .get("networks")
        .and_then(Value::as_mapping)
        .map(|mapping| {
            mapping
                .keys()
                .filter_map(|name| name.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    for (name, entry) in services(&document) {
        for network in joined(&entry) {
            assert!(
                declared.contains(&network),
                "{name} joins undeclared {network}"
            );
        }
    }
}

#[test]
fn every_fixed_address_lies_in_its_subnet_and_outside_what_the_engine_hands_out() {
    let project = shipped();
    for placed in project.topology.placed.values() {
        let Placed::On(on) = placed else { continue };
        for (network, address) in on {
            let Some(address) = address else { continue };
            let Some(fixed) = project
                .topology
                .networks
                .get(network)
                .and_then(|declared| declared.fixed)
            else {
                unreachable!("{network} fixes {address} without a fixed subnet");
            };
            assert!(within(*address, fixed.whole), "{address} outside {network}");
            assert!(
                !within(*address, fixed.handed_out),
                "{address} on {network} lies in what the engine hands out"
            );
        }
    }
}

/// Whether `address` lies in `block`.
fn within(address: Ipv4Addr, (first, prefix): (Ipv4Addr, u8)) -> bool {
    let mask = u32::MAX.checked_shl(32 - u32::from(prefix)).unwrap_or(0);
    u32::from(address) & mask == u32::from(first) & mask
}

/// The networks a default Docker install draws from its own pools: sixteen `/16`s of
/// `172.16.0.0/12` and sixteen `/20`s of `192.168.0.0/16`, less the one its own bridge
/// holds.
const DEFAULT_POOLS: usize = 31;

/// Every network of the project with every part the bundle installs installed, with the
/// subnet lemonfiber creates it with where it gives one.
fn given_subnets() -> Vec<(String, Option<(Ipv4Addr, u8)>)> {
    let Ok(manifest) = Manifest::from_toml(STACK) else {
        unreachable!("the embedded stack parses; the manifest crate asserts it separately");
    };
    let parts = lemonfiber_testing::adapted::installed_parts();
    lemonfiber_core::project::topology(&manifest, &parts, &Chosen::read(None), false, &|_| None)
        .networks
        .into_iter()
        .map(|(name, network)| (name, network.subnet))
        .collect()
}

/// With every part the bundle installs moved in place, each network names its own subnet
/// in the range lemonfiber holds, and no two of them meet.
#[test]
fn the_engine_draws_no_network_from_its_own_pools_and_no_two_subnets_meet() {
    let declared = given_subnets();
    let drawn: Vec<&String> = declared
        .iter()
        .filter(|(_, subnet)| subnet.is_none())
        .map(|(name, _)| name)
        .collect();

    assert!(
        declared.len() > DEFAULT_POOLS,
        "the stack asks for more networks than a default install's pools hold, which is why each names its subnet"
    );
    assert!(drawn.is_empty(), "drawn from the engine's pools: {drawn:?}");
    let subnets: Vec<(&String, (Ipv4Addr, u8))> = declared
        .iter()
        .filter_map(|(name, subnet)| Some((name, (*subnet)?)))
        .collect();
    for (at, (name, subnet)) in subnets.iter().enumerate() {
        assert!(
            within(subnet.0, lemonfiber_core::topology::RANGE),
            "{name} at {subnet:?} outside the range lemonfiber holds"
        );
        for (other_name, other) in subnets.iter().skip(at + 1) {
            assert!(
                !within(other.0, *subnet) && !within(subnet.0, *other),
                "{name} at {subnet:?} meets {other_name} at {other:?}"
            );
        }
    }
}

#[test]
fn no_service_mounts_the_library_twice() {
    for (name, entry) in services(&document(&shipped())) {
        let libraries = entry
            .get("volumes")
            .and_then(Value::as_sequence)
            .map(|volumes| {
                volumes
                    .iter()
                    .filter_map(Value::as_str)
                    .filter(|volume| volume.split(':').nth(1) == Some("/data"))
                    .count()
            })
            .unwrap_or_default();
        assert!(libraries <= 1, "{name} mounts /data {libraries} times");
    }
}

#[test]
fn a_service_the_host_runs_gets_no_entry() {
    let Ok(manifest) = Manifest::from_toml(STACK) else {
        unreachable!("the embedded stack parses");
    };
    let written: BTreeSet<String> = services(&document(&shipped()))
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    for service in &manifest.services {
        assert_eq!(
            written.contains(&service.id),
            !service.host_managed,
            "{} is host managed: {}",
            service.id,
            service.host_managed
        );
    }
}

/// The fixed addresses `service` holds in the shipped project, in any order.
fn fixed(project: &Project, service: &str) -> BTreeSet<Ipv4Addr> {
    match project.topology.placed.get(service) {
        Some(Placed::On(on)) => on.values().flatten().copied().collect(),
        _ => BTreeSet::new(),
    }
}

#[test]
fn the_door_and_the_proxy_hold_the_addresses_each_side_trusts() {
    let project = installed();
    assert_eq!(
        fixed(&project, "door-fence"),
        BTreeSet::from([
            lemonfiber_core::topology::DOOR_ON_PROXY,
            lemonfiber_core::topology::DOOR_ON_MEDIA
        ])
    );
    assert_eq!(
        fixed(&project, "caddy"),
        BTreeSet::from([lemonfiber_core::topology::PROXY_ON_PROXY])
    );
}

/// What `entry` publishes.
fn published(entry: &Value) -> Vec<String> {
    entry
        .get("ports")
        .and_then(Value::as_sequence)
        .into_iter()
        .flatten()
        .filter_map(|port| port.as_str().map(str::to_owned))
        .collect()
}

/// The services of `project` that run behind a fence holding only what is inside the stack,
/// and those behind one refusing every private address, each with what its fence publishes.
fn behind(project: &Project) -> [BTreeMap<String, Vec<String>>; 2] {
    let services: BTreeMap<String, Value> = services(&document(project)).into_iter().collect();
    let (inward, outward): (BTreeMap<_, _>, BTreeMap<_, _>) = project
        .fences
        .iter()
        .filter_map(|(service, fence)| Some((service.clone(), services.get(fence)?)))
        .partition(|(_, fence)| fence.get("command").is_some());
    [inward, outward].map(|held| {
        held.into_iter()
            .map(|(service, fence)| (service, published(fence)))
            .collect()
    })
}

/// Every plugin the bundle offers, read from the copy this build carries.
fn offered() -> Vec<Installed> {
    lemonfiber_bundled::PINNED
        .iter()
        .filter(|one| one.stage == Some(lemonfiber_bundled::Stage::Offered))
        .map(|one| {
            let Ok(manifest) = lemonfiber_plugin::Manifest::from_toml(one.copy) else {
                unreachable!("{}'s copy in the bundle reads", one.first_party.plugin);
            };
            Installed::of(&manifest)
        })
        .collect()
}

/// Each confined service of `project` that publishes a port of its own, fences apart.
fn publishing_themselves(project: &Project) -> Vec<String> {
    services(&document(project))
        .into_iter()
        .filter(|(name, entry)| {
            entry.get("read_only").is_some()
                && !project.fences.values().any(|fence| fence == name)
                && !published(entry).is_empty()
        })
        .map(|(name, _)| name)
        .collect()
}

#[test]
fn every_confined_service_of_the_bundle_that_publishes_a_port_runs_behind_a_fence() {
    let project = installed();
    let [inward, outward] = behind(&project);
    let contract = |port: u16| vec![format!("127.0.0.1::{port}")];

    assert_eq!(project.unfenced, Vec::new());
    assert_eq!(
        inward,
        BTreeMap::from([
            ("caddy-adapter".to_owned(), contract(8080)),
            (
                "decline".to_owned(),
                vec!["0.0.0.0:5056:8080".to_owned(), "127.0.0.1::8081".to_owned()]
            ),
            (
                "door".to_owned(),
                vec![
                    "0.0.0.0:8096:8096".to_owned(),
                    "0.0.0.0:8920:8920".to_owned(),
                    "127.0.0.1::8081".to_owned()
                ]
            ),
            ("flaresolverr-adapter".to_owned(), contract(8080)),
            ("gluetun-adapter".to_owned(), contract(8080)),
            ("homepage-adapter".to_owned(), contract(8080)),
            ("recyclarr-adapter".to_owned(), contract(8080)),
            ("request-gate".to_owned(), contract(5058)),
            (
                "trackarr-tracker".to_owned(),
                vec!["0.0.0.0:6969:8080".to_owned()]
            ),
            ("unpackerr-adapter".to_owned(), contract(8080)),
        ])
    );
    assert_eq!(
        outward,
        BTreeMap::from([("flaresolverr".to_owned(), Vec::new())])
    );
    assert_eq!(publishing_themselves(&project), Vec::<String>::new());
}

#[test]
fn every_confined_service_of_an_offered_plugin_that_publishes_a_port_runs_behind_a_fence() {
    let mut held = BTreeSet::new();
    for installed in offered() {
        let project = started(std::slice::from_ref(&installed));
        let [inward, _] = behind(&project);
        let plugin = &installed.plugin;

        assert_eq!(project.unfenced, Vec::new(), "{plugin}");
        assert_eq!(
            publishing_themselves(&project),
            Vec::<String>::new(),
            "{plugin}"
        );
        for placed in installed
            .services
            .iter()
            .filter(|placed| placed.fields.posture == Posture::Confined && placed.publishes())
        {
            assert!(
                inward
                    .get(&placed.service)
                    .is_some_and(|ports| !ports.is_empty()),
                "{plugin}: {}: {inward:?}",
                placed.service
            );
            held.insert(placed.service.clone());
        }
    }
    assert!(held.contains("byparr-adapter"), "{held:?}");
}
