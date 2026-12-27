use lemonfiber_manifest::container::inside::Internal;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use lemonfiber_manifest::container::Network;
use serde_norway::Value as Yaml;

use super::super::{generated, Project, Reading, UNFENCED};
use super::{carried, entry, environment, ports, sequence, text};
use crate::fence::Unfenced;
use crate::plugin::Installed;
use crate::test_support::fencing::settled;
use crate::test_support::{a_placed, an_installed};
use crate::wiring::Chosen;

const FENCE: &str = "ghcr.io/lemonfiber/fence:0.18.0@sha256:9e1d000000000000000000000000000000000000000000000000000000000000";

const HOST: [IpAddr; 2] = [
    IpAddr::V4(Ipv4Addr::new(203, 0, 113, 7)),
    IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1)),
];

fn fenced(id: &str) -> Installed {
    let mut solver = a_placed(id, &[], Some(18191));
    solver.fields.network = Some(Network {
        via: None,
        fenced: true,
        internal: Internal::Declared(false),
        egress_for: None,
        fronted: false,
    });
    an_installed(id, vec![solver])
}

fn written(installed: &[Installed], fence: Option<&str>, host: &[IpAddr]) -> Project {
    written_holding(installed, (fence, host), true)
}

fn written_holding(
    installed: &[Installed],
    (fence, host): (Option<&str>, &[IpAddr]),
    nftables: bool,
) -> Project {
    settled(|networks| {
        generated(
            &carried(),
            installed,
            &Chosen::read(None),
            &Reading {
                fence,
                host,
                networks,
                nftables,
                ..Reading::bare()
            },
        )
    })
}

fn waits_on(entry: &Yaml, host: &str) -> (String, bool) {
    let waiting = entry
        .get("depends_on")
        .and_then(|depends| depends.get(host))
        .cloned()
        .unwrap_or_default();
    (
        text(&waiting, "condition"),
        waiting
            .get("restart")
            .and_then(Yaml::as_bool)
            .unwrap_or_default(),
    )
}

#[test]
fn a_fenced_service_runs_inside_its_fence_which_holds_its_networks_and_ports_and_starts_first() {
    let project = written(&[fenced("solver")], Some(FENCE), &HOST);
    let solver = entry(&project, "solver");
    let fence = entry(&project, "solver-fence");

    assert_eq!(text(&solver, "network_mode"), "service:solver-fence");
    assert!(ports(&solver).is_empty());
    assert!(solver.get("networks").is_none());
    assert_eq!(
        waits_on(&solver, "solver-fence"),
        ("service_healthy".to_owned(), true)
    );
    assert_eq!(text(&fence, "image"), FENCE);
    assert!(ports(&fence).iter().any(|port| port.contains("18191")));
    assert!(fence.get("networks").is_some());
    assert_eq!(
        environment(&fence, crate::fence::HOST_ADDRESSES),
        "203.0.113.7,2001:db8::1"
    );
    assert_eq!(sequence(&fence, "profiles"), sequence(&solver, "profiles"));
    assert!(project.unfenced.is_empty());
}

/// Whatever reaches a fenced service by its id reaches it through its fence, which answers
/// to that id on every network it holds, and nothing else answers to it.
#[test]
fn the_fence_answers_to_its_services_id_on_every_network_it_holds() {
    let project = written(&[fenced("solver")], Some(FENCE), &HOST);
    let networks = entry(&project, "solver-fence")
        .get("networks")
        .and_then(Yaml::as_mapping)
        .cloned()
        .unwrap_or_default();

    assert!(!networks.is_empty());
    for (name, held) in &networks {
        assert_eq!(sequence(held, "aliases"), ["solver"], "{name:?}");
    }
}

/// The fence is written as its requirement names it: a read-only root, no kernel
/// capability but `NET_ADMIN`, the image's own user, no mount, no new privileges, at most
/// 1024 processes and a memory limit of 32 MiB.
#[test]
fn the_fence_is_written_with_the_one_posture_its_requirement_names() {
    let project = written(&[fenced("solver")], Some(FENCE), &HOST);
    let fence = entry(&project, "solver-fence");

    assert_eq!(fence.get("read_only").and_then(Yaml::as_bool), Some(true));
    assert_eq!(sequence(&fence, "cap_drop"), ["ALL"]);
    assert_eq!(sequence(&fence, "cap_add"), ["NET_ADMIN"]);
    assert!(fence.get("user").is_none());
    assert!(sequence(&fence, "volumes").is_empty());
    assert!(sequence(&fence, "tmpfs").is_empty());
    assert!(sequence(&fence, "devices").is_empty());
    assert_eq!(sequence(&fence, "security_opt"), ["no-new-privileges:true"]);
    assert_eq!(fence.get("pids_limit").and_then(Yaml::as_u64), Some(1024));
    assert_eq!(text(&fence, "mem_limit"), "32m");
    assert!(!sequence(&entry(&project, "solver"), "cap_add").contains(&"NET_ADMIN".to_owned()));
}

#[test]
fn a_fenced_service_no_fence_can_be_written_for_is_held_back_on_no_network() {
    let mut taken = fenced("solver");
    taken.services.push(a_placed("solver-fence", &[], None));
    for (installed, fence, host, nftables, why) in [
        (
            fenced("solver"),
            None,
            HOST.as_slice(),
            true,
            Unfenced::Unpinned,
        ),
        (
            fenced("solver"),
            Some(FENCE),
            HOST.as_slice(),
            false,
            Unfenced::Unheld,
        ),
        (
            fenced("solver"),
            Some(FENCE),
            [].as_slice(),
            true,
            Unfenced::Unaddressed,
        ),
        (taken, Some(FENCE), HOST.as_slice(), true, Unfenced::Taken),
    ] {
        let project = written_holding(&[installed], (fence, host), nftables);
        let solver = entry(&project, "solver");

        assert_eq!(sequence(&solver, "profiles"), [UNFENCED], "{why:?}");
        assert_eq!(text(&solver, "network_mode"), "none", "{why:?}");
        assert!(ports(&solver).is_empty(), "{why:?}");
        assert_eq!(
            project
                .unfenced
                .iter()
                .filter(|(service, _)| service == "solver")
                .collect::<Vec<_>>(),
            vec![&("solver".to_owned(), why)]
        );
        assert_ne!(
            text(&entry(&project, "solver-fence"), "image"),
            FENCE,
            "{why:?}"
        );
    }
}

/// Of the engine's host's addresses, a fence is handed each its rules refuse by no range, and
/// the loopback ones: the rest change with every container, and leaving them out lets
/// nothing through. A host with none but those is handed them all.
#[test]
fn a_fence_is_handed_the_hosts_addresses_no_range_refuses_already() {
    let read =
        |all: &[&str]| -> Vec<IpAddr> { all.iter().filter_map(|one| one.parse().ok()).collect() };
    let public = read(&["8.8.8.8", "2606:4700:4700::1111"]);
    let left_out = read(&[
        "10.80.0.1",
        "100.64.0.9",
        "169.254.3.4",
        "192.168.1.20",
        "fd00::7",
        "fe80::1",
    ]);
    let host = [read(&["127.0.0.1"]), left_out.clone(), public.clone()].concat();

    assert!(left_out
        .iter()
        .all(|one| lemonfiber_outward::internal(*one)));
    assert_eq!(
        crate::fence::outside(&host),
        [read(&["127.0.0.1"]), public].concat()
    );
    assert_eq!(crate::fence::outside(&left_out), left_out);
}
