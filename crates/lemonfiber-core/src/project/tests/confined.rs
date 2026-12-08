//! A confined service that publishes a port: run inside a fence holding only what is inside
//! its own networks, since the network carrying its port routes off the host through its
//! gateway, whatever it declares.

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr};

use lemonfiber_manifest::container::{Network, Posture};

use super::super::{generated, Project, Reading};
use super::{carried, entry, ports, sequence, text};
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
    generated(
        &carried(),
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
