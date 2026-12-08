//! A confined service that publishes a port: run inside a fence holding only what is inside
//! its own networks, since the network carrying its port routes off the host through its
//! gateway, whatever it declares.

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr};

use lemonfiber_manifest::container::egressed::{Egress, Host};
use lemonfiber_manifest::container::{Network, Posture, Publish};
use lemonfiber_manifest::Manifest;
use serde_norway::Value as Yaml;

use super::super::{generated, Project, Reading};
use super::{carried, entry, inside_the_guard, ports, sequence, text};
use crate::fence::{Answered, Rules};
use crate::plugin::{Installed, Reached};
use crate::test_support::{a_placed, an_installed};
use crate::topology::Placed;
use crate::wiring::Chosen;

const FENCE: &str = "ghcr.io/lemonfiber/fence:0.19.0@sha256:9e1d000000000000000000000000000000000000000000000000000000000000";

const HOST: [IpAddr; 1] = [IpAddr::V4(Ipv4Addr::new(203, 0, 113, 7))];

/// A plugin's service `id`, in `posture`, publishing its port on loopback where
/// `publishing`, and declaring itself fenced where `fenced`.
fn lookup(id: &str, posture: Posture, publishing: bool, fenced: bool) -> Installed {
    let mut lookup = a_placed(id, &[], Some(4000));
    lookup.fields.posture = posture;
    lookup.reached = publishing.then_some(Reached::Loopback {
        port: 4000,
        group: None,
    });
    lookup.fields.network = fenced.then(|| Network {
        fenced: true,
        ..Network::default()
    });
    an_installed(id, vec![lookup])
}

fn written(installed: &[Installed], networks: &BTreeMap<String, Answered>) -> Project {
    written_over(&carried(), installed, networks)
}

fn written_over(
    manifest: &Manifest,
    installed: &[Installed],
    networks: &BTreeMap<String, Answered>,
) -> Project {
    generated(
        manifest,
        installed,
        &Chosen::read(None),
        &Reading {
            fence: Some(FENCE),
            host: &HOST,
            nftables: true,
            networks,
            ..Reading::bare()
        },
    )
}

/// Each network `project` gives anything, answered by the engine with a subnet of its own.
fn answered(project: &Project) -> BTreeMap<String, Answered> {
    project
        .topology
        .networks
        .keys()
        .zip(0_u16..)
        .filter_map(|(network, slot)| {
            let [high, low] = slot.to_be_bytes();
            let answered = Answered::of(
                &format!("10.{high}.{low}.0/24"),
                &format!("10.{high}.{low}.1"),
                &format!("id-{network}"),
            )?;
            Some((network.clone(), answered))
        })
        .collect()
}

/// `installed` written with every network it declares answered.
fn settled(installed: &[Installed]) -> Project {
    let networks = answered(&written(installed, &BTreeMap::new()));
    written(installed, &networks)
}

#[test]
fn a_confined_service_publishing_a_port_runs_inside_a_fence_holding_only_what_is_inside() {
    for fenced in [false, true] {
        let project = settled(&[lookup("lookup", Posture::Confined, true, fenced)]);
        let lookup = entry(&project, "lookup");
        let fence = entry(&project, "lookup-fence");

        assert!(
            !project.unfenced.iter().any(|(id, _)| id == "lookup"),
            "{fenced}: {:?}",
            project.unfenced
        );
        assert_eq!(text(&lookup, "network_mode"), "service:lookup-fence");
        assert!(ports(&lookup).is_empty(), "{fenced}");
        assert_eq!(ports(&fence), ["127.0.0.1::4000"], "{fenced}");
        assert_eq!(sequence(&fence, "command"), ["stack"], "{fenced}");
        assert_eq!(sequence(&fence, "dns_search"), ["."], "{fenced}");
        assert_eq!(
            project.topology.placed.get("lookup"),
            Some(&Placed::Inside("lookup-fence".to_owned()))
        );
    }
}

#[test]
fn only_a_confined_service_that_publishes_is_fenced_for_it() {
    for (posture, publishing, fenced, rules) in [
        (Posture::Confined, true, false, Some(Rules::Inward)),
        (Posture::Confined, true, true, Some(Rules::Inward)),
        (Posture::Confined, false, false, None),
        (Posture::Confined, false, true, Some(Rules::Outward)),
        (Posture::Standard, true, false, None),
        (Posture::Standard, true, true, Some(Rules::Outward)),
    ] {
        let project = settled(&[lookup("lookup", posture, publishing, fenced)]);
        let fence = entry(&project, "lookup-fence");
        let held = (!fence.is_null()).then(|| {
            if sequence(&fence, "command") == ["stack"] {
                Rules::Inward
            } else {
                Rules::Outward
            }
        });

        assert_eq!(
            held, rules,
            "{posture:?}, publishing {publishing}, fenced {fenced}"
        );
    }
}

/// What the engine is asked before a start is read from the very inputs the start writes
/// from: every service it says runs behind a fence is written inside one or held back for
/// want of one, every service it says declares egress is written beside one or held back,
/// and no other is.
#[test]
fn what_is_asked_before_a_start_is_what_the_start_writes_behind_a_fence_or_beside_an_egress() {
    let mut internal = a_placed("dashy", &[], Some(4100));
    internal.fields.network = Some(Network {
        internal: true,
        ..Network::default()
    });
    let mut egressed = a_placed("requests", &[], Some(5055));
    egressed.fields.egress = Some(Egress {
        hosts: vec![Host {
            host: "api.themoviedb.org".to_owned(),
            read_from: vec!["server/index.ts:186".to_owned()],
        }],
        opens: Vec::new(),
        read_at: None,
    });
    let installed = [
        lookup("lookup", Posture::Confined, true, false),
        lookup("solver", Posture::Standard, true, true),
        lookup("quiet", Posture::Confined, false, false),
        lookup("open", Posture::Standard, true, false),
        an_installed("dashy", vec![internal]),
        an_installed("requests", vec![egressed]),
    ];
    let project = settled(&installed);
    let guarded = crate::project::guarded(&carried(), &installed, &Chosen::read(None), false);

    let mut fenced: Vec<String> = project
        .topology
        .placed
        .iter()
        .filter(|(id, placed)| **placed == Placed::Inside(crate::fence::of(id)))
        .map(|(id, _)| id.clone())
        .chain(project.unfenced.iter().map(|(id, _)| id.clone()))
        .collect();
    fenced.sort();
    fenced.dedup();
    let mut asked = guarded.fenced.clone();
    asked.sort();
    assert_eq!(asked, fenced);
    for id in ["lookup", "solver", "dashy"] {
        assert!(asked.contains(&id.to_owned()), "{id}: {asked:?}");
    }
    for id in ["quiet", "open", "requests"] {
        assert!(!asked.contains(&id.to_owned()), "{id}: {asked:?}");
    }
    assert_eq!(guarded.egressed, ["requests"]);
}

/// A service running inside a confined service that publishes a port runs in the network
/// namespace of that service's fence: its ports are the fence's, the fence answers to its
/// name, and it waits for the fence and is restarted whenever the fence is, since a
/// namespace created again leaves behind everything still joined to the one it replaced.
#[test]
fn a_service_inside_a_fenced_one_is_reached_through_the_fence_and_restarted_with_it() {
    let mut manifest = carried();
    manifest.services.retain(|service| {
        !service
            .provides
            .iter()
            .any(|one| one == "network.egress-guard")
    });
    let mut tunnel = a_placed("tunnel", &["network.egress-guard"], Some(8000));
    tunnel.fields.posture = Posture::Confined;
    tunnel.reached = Some(Reached::Loopback {
        port: 8000,
        group: None,
    });
    let mut client = a_placed("client", &[], Some(18999));
    client.fields.network = Some(inside_the_guard());
    client.fields.publish = vec![Publish {
        port: 18998,
        listens: None,
    }];
    let installed = [
        an_installed("tunnel", vec![tunnel]),
        an_installed("client", vec![client]),
    ];
    let networks = answered(&written_over(&manifest, &installed, &BTreeMap::new()));
    let project = written_over(&manifest, &installed, &networks);
    let fence = entry(&project, "tunnel-fence");
    let client = entry(&project, "client");
    let waits = |entry: &Yaml, on: &str| {
        entry
            .get("depends_on")
            .and_then(|waiting| waiting.get(on))
            .and_then(|waiting| waiting.get("restart"))
            .and_then(Yaml::as_bool)
    };

    assert_eq!(text(&client, "network_mode"), "service:tunnel");
    assert_eq!(waits(&client, "tunnel"), Some(true));
    assert_eq!(waits(&client, "tunnel-fence"), Some(true));
    assert_eq!(
        waits(&entry(&project, "tunnel"), "tunnel-fence"),
        Some(true)
    );
    assert!(ports(&client).is_empty());
    assert!(ports(&entry(&project, "tunnel")).is_empty());
    let published = ports(&fence);
    assert!(
        published.iter().any(|port| port.contains("18998")),
        "{published:?}"
    );
    let named = serde_norway::to_string(&fence).unwrap_or_default();
    assert!(named.contains("client"), "{named}");
}
