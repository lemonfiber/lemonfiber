use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use lemonfiber_manifest::container::Posture;
use lemonfiber_manifest::container::egressed::{Egress, Host, Opens};
use serde_norway::Value as Yaml;

use super::super::{Project, Reading, UNEGRESSED, generated};
use super::{carried, entry, environment, ports, sequence, text};
use crate::egress::{BYPASS, HOST_ADDRESSES, HOSTS, OPEN, PROXY, Unegressed};
use crate::plugin::Installed;
use crate::test_support::{a_placed, an_installed};
use crate::wiring::Chosen;

/// The egress image the bundle pins.
pub(super) const EGRESS: &str = "ghcr.io/lemonfiber/egress:0.20.0@sha256:0a63000000000000000000000000000000000000000000000000000000000000";

/// The addresses of the engine's host, as the engine answered them.
pub(super) const MACHINE: [IpAddr; 2] = [
    IpAddr::V4(Ipv4Addr::new(192, 168, 1, 20)),
    IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1)),
];

fn host(name: &str) -> Host {
    Host {
        host: name.to_owned(),
        read_from: vec!["server/index.ts:186".to_owned()],
    }
}

fn egressed(id: &str, posture: Posture) -> Installed {
    let mut lookup = a_placed(id, &[], Some(5055));
    lookup.fields.posture = posture;
    lookup.fields.egress = Some(Egress {
        hosts: vec![host("api.themoviedb.org")],
        opens: vec![Opens {
            name: "Image cache".to_owned(),
            hosts: vec![host("image.tmdb.org")],
            settings: vec![format!("{id}:image_cache")],
            plex_link: None,
        }],
        read_at: None,
    });
    an_installed(id, vec![lookup])
}

fn written(
    installed: &[Installed],
    egress: Option<&str>,
    setting: &dyn Fn(&str) -> Option<String>,
) -> Project {
    written_on(installed, egress, setting, &MACHINE)
}

/// What `installed` is written as on a host the engine answered `host` for.
fn written_on(
    installed: &[Installed],
    egress: Option<&str>,
    setting: &dyn Fn(&str) -> Option<String>,
    host: &[IpAddr],
) -> Project {
    generated(
        &carried(),
        installed,
        &Chosen::read(None),
        &Reading {
            setting,
            egress,
            host,
            ..Reading::bare()
        },
    )
}

#[test]
fn an_egress_is_written_beside_a_service_declaring_one_and_starts_with_it() {
    let project = written(
        &[egressed("lookup", Posture::Standard)],
        Some(EGRESS),
        &|_| None,
    );
    let lookup = entry(&project, "lookup");
    let egress = entry(&project, "lookup-egress");

    assert_eq!(text(&egress, "image"), EGRESS);
    assert_eq!(environment(&egress, HOSTS), "api.themoviedb.org");
    assert_eq!(sequence(&egress, "profiles"), sequence(&lookup, "profiles"));
    assert!(ports(&egress).is_empty());
    assert!(ports(&lookup).is_empty());
    assert!(project.unegressed.is_empty());
    assert_eq!(
        sequence(&egress, "networks"),
        ["egress__lookup__lookup-egress", "own__lookup-egress"]
    );
    assert!(sequence(&lookup, "networks").contains(&"egress__lookup__lookup-egress".to_owned()));
}

#[test]
fn the_egress_written_beside_a_service_is_named_among_what_starting_it_addresses() {
    let services = ["lookup".to_owned(), "jellyfin".to_owned()];
    let written_for = |egress| {
        written(&[egressed("lookup", Posture::Standard)], egress, &|_| None).egresses_of(&services)
    };

    assert_eq!(written_for(Some(EGRESS)), ["lookup-egress"]);
    assert!(written_for(None).is_empty());
}

#[test]
fn a_service_declaring_egress_is_pointed_at_its_egress_and_reaches_the_stack_directly() {
    let project = written(
        &[egressed("lookup", Posture::Standard)],
        Some(EGRESS),
        &|_| None,
    );
    let lookup = entry(&project, "lookup");
    let bypassed = environment(&lookup, BYPASS);
    let bypassed: Vec<&str> = bypassed.split(',').collect();

    assert_eq!(environment(&lookup, PROXY), "http://lookup-egress:3128");
    assert_eq!(bypassed.get(..2), Some(&["localhost", "127.0.0.1"][..]));
    assert!(bypassed.contains(&"lookup-egress"), "{bypassed:?}");
    assert!(bypassed.contains(&"jellyfin"), "{bypassed:?}");
    assert!(!bypassed.contains(&"lookup"), "{bypassed:?}");
    for unpointed in ["lookup-egress", "jellyfin"] {
        let entry = entry(&project, unpointed);
        assert!(environment(&entry, PROXY).is_empty(), "{unpointed}");
        assert!(environment(&entry, BYPASS).is_empty(), "{unpointed}");
    }
}

#[test]
fn a_service_declaring_egress_held_back_for_want_of_one_is_pointed_at_nothing() {
    let project = written(&[egressed("lookup", Posture::Standard)], None, &|_| None);
    let lookup = entry(&project, "lookup");

    assert!(environment(&lookup, PROXY).is_empty());
    assert!(environment(&lookup, BYPASS).is_empty());
}

#[test]
fn a_service_declaring_egress_is_handed_the_route_through_its_egress_to_the_hosts_it_carries() {
    let project = written(
        &[egressed("lookup", Posture::Standard)],
        Some(EGRESS),
        &|_| None,
    );
    let route = project.routes_out.get("lookup");

    assert_eq!(
        route.and_then(|route| route.proxy.as_deref()),
        Some("http://lookup-egress:3128")
    );
    assert_eq!(
        route.map(|route| route.carried.iter().map(String::as_str).collect::<Vec<_>>()),
        Some(vec!["api.themoviedb.org"])
    );
    let direct = route.map(|route| route.direct.clone()).unwrap_or_default();
    assert!(direct.contains("lookup-egress"), "{direct:?}");
    assert!(!direct.contains("lookup"), "{direct:?}");
}

#[test]
fn the_hosts_an_operators_setting_opens_are_carried_on_the_route_handed() {
    let open = |name: &str| (name == "lookup:image_cache").then(|| OPEN.to_owned());
    let project = written(
        &[egressed("lookup", Posture::Standard)],
        Some(EGRESS),
        &open,
    );

    assert_eq!(
        project.routes_out.get("lookup").map(|route| route
            .carried
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()),
        Some(vec!["api.themoviedb.org", "image.tmdb.org"])
    );
}

#[test]
fn a_service_declaring_egress_held_back_is_handed_no_route() {
    let project = written(&[egressed("lookup", Posture::Standard)], None, &|_| None);

    assert!(project.routes_out.is_empty());
}

/// The egress is written as its requirement names it: a read-only root, no kernel
/// capability, the image's own user, no mount, no secret, no published port, no new
/// privileges, at most 64 processes and a memory limit of 32 MiB.
#[test]
fn the_egress_is_written_with_the_one_posture_its_requirement_names() {
    let project = written(
        &[egressed("lookup", Posture::Standard)],
        Some(EGRESS),
        &|_| None,
    );
    let egress = entry(&project, "lookup-egress");

    assert_eq!(egress.get("read_only").and_then(Yaml::as_bool), Some(true));
    assert_eq!(sequence(&egress, "cap_drop"), ["ALL"]);
    assert!(sequence(&egress, "cap_add").is_empty());
    assert!(egress.get("user").is_none());
    assert!(sequence(&egress, "volumes").is_empty());
    assert!(sequence(&egress, "env_file").is_empty());
    assert!(sequence(&egress, "tmpfs").is_empty());
    assert_eq!(
        sequence(&egress, "security_opt"),
        ["no-new-privileges:true"]
    );
    assert_eq!(egress.get("pids_limit").and_then(Yaml::as_u64), Some(64));
    assert_eq!(text(&egress, "mem_limit"), "32m");
}

/// Whatever its posture, the service declaring egress is on no network translating its
/// addresses off the host, and its egress alone is.
#[test]
fn a_service_declaring_egress_has_no_route_off_the_host_and_its_egress_alone_has() {
    for posture in [Posture::Standard, Posture::Confined] {
        let project = written(&[egressed("lookup", posture)], Some(EGRESS), &|_| None);
        let on = |id: &str| {
            project
                .topology
                .placed
                .get(id)
                .and_then(crate::topology::Placed::on)
                .cloned()
                .unwrap_or_default()
        };

        assert!(
            on("lookup").keys().all(|network| project
                .topology
                .networks
                .get(network)
                .is_some_and(|held| !held.masquerade)),
            "{posture:?}"
        );
        assert_eq!(
            on("lookup-egress")
                .keys()
                .filter(|network| project
                    .topology
                    .networks
                    .get(*network)
                    .is_some_and(|held| held.masquerade))
                .collect::<Vec<_>>(),
            ["own__lookup-egress"],
            "{posture:?}"
        );
    }
}

/// Nothing of a service declaring egress is published on the host, whatever its tier,
/// so it has no network of its own and is on networks with no route off the host alone,
/// while the stack's proxy still has a route to the port it listens on.
#[test]
fn nothing_of_a_service_declaring_egress_is_published_and_it_is_on_internal_networks_alone() {
    let household = crate::plugin::Reached::Household {
        port: 5055,
        hostname: "requests".to_owned(),
        group: None,
    };
    let loopback = crate::plugin::Reached::Loopback {
        port: 5055,
        group: None,
    };
    for reached in [Some(household), Some(loopback), None] {
        for posture in [Posture::Standard, Posture::Confined] {
            let mut installed = egressed("lookup", posture);
            for placed in &mut installed.services {
                placed.reached.clone_from(&reached);
            }
            let project = written(std::slice::from_ref(&installed), Some(EGRESS), &|_| None);
            let on = project
                .topology
                .placed
                .get("lookup")
                .and_then(crate::topology::Placed::on)
                .cloned()
                .unwrap_or_default();

            assert!(ports(&entry(&project, "lookup")).is_empty(), "{reached:?}");
            assert!(!project.topology.networks.contains_key("own__lookup"));
            assert!(!on.is_empty(), "{posture:?}");
            assert!(
                on.keys().all(|network| project
                    .topology
                    .networks
                    .get(network)
                    .is_some_and(|held| held.internal)),
                "{posture:?}: {on:?}"
            );
            assert!(
                installed
                    .services
                    .iter()
                    .all(|placed| placed.published().is_none() && placed.ports().next().is_none())
            );
        }
    }
    let mut installed = egressed("lookup", Posture::Standard);
    for placed in &mut installed.services {
        placed.reached = Some(crate::plugin::Reached::Household {
            port: 5055,
            hostname: "requests".to_owned(),
            group: None,
        });
    }
    assert_eq!(
        crate::plugin::household_routes(&[installed], "home.example.org")
            .into_iter()
            .map(|route| (route.name, route.host, route.port))
            .collect::<Vec<_>>(),
        [(
            "requests.home.example.org".to_owned(),
            "lookup".to_owned(),
            5055
        )]
    );
}

#[test]
fn the_hosts_an_operators_setting_opens_are_handed_on_the_next_apply() {
    let open = |name: &str| (name == "lookup:image_cache").then(|| OPEN.to_owned());
    let project = written(
        &[egressed("lookup", Posture::Standard)],
        Some(EGRESS),
        &open,
    );

    assert_eq!(
        environment(&entry(&project, "lookup-egress"), HOSTS),
        "api.themoviedb.org,image.tmdb.org"
    );
}

#[test]
fn the_egress_is_handed_the_addresses_of_the_engines_host_as_the_engine_last_answered() {
    let moved = [IpAddr::V4(Ipv4Addr::new(192, 168, 1, 57))];
    for (host, handed) in [
        (&MACHINE[..], "192.168.1.20,2001:db8::1"),
        (&moved[..], "192.168.1.57"),
    ] {
        let project = written_on(
            &[egressed("lookup", Posture::Standard)],
            Some(EGRESS),
            &|_| None,
            host,
        );

        assert_eq!(
            environment(&entry(&project, "lookup-egress"), HOST_ADDRESSES),
            handed
        );
        assert!(project.unegressed.is_empty(), "{handed}");
    }
}

/// The addresses the egress refuses by a range are not handed to it, those of the interfaces
/// the engine makes for containers among them, so its entry stays as it is as they come and go.
#[test]
fn the_egress_is_handed_no_address_of_the_host_a_range_refuses_already() {
    let read =
        |all: &[&str]| -> Vec<IpAddr> { all.iter().filter_map(|one| one.parse().ok()).collect() };
    let written = |host: &[&str]| {
        environment(
            &entry(
                &written_on(
                    &[egressed("lookup", Posture::Standard)],
                    Some(EGRESS),
                    &|_| None,
                    &read(host),
                ),
                "lookup-egress",
            ),
            HOST_ADDRESSES,
        )
    };

    let before = written(&["10.80.1.49", "127.0.0.1", "8.8.8.8", "fe80::1"]);
    let after = written(&["10.80.1.49", "127.0.0.1", "8.8.8.8", "fe80::1", "fe80::2"]);

    assert_eq!(before, "127.0.0.1,8.8.8.8");
    assert_eq!(before, after);
}

#[test]
fn a_service_declaring_egress_no_egress_can_be_written_for_is_held_back_on_no_network() {
    let mut taken = egressed("lookup", Posture::Standard);
    taken.services.push(a_placed("lookup-egress", &[], None));
    for (installed, egress, host, why) in [
        (
            egressed("lookup", Posture::Standard),
            None,
            &MACHINE[..],
            Unegressed::Unpinned,
        ),
        (taken, Some(EGRESS), &MACHINE[..], Unegressed::Taken),
        (
            egressed("lookup", Posture::Standard),
            Some(EGRESS),
            &[][..],
            Unegressed::Unaddressed,
        ),
    ] {
        let project = written_on(&[installed], egress, &|_| None, host);
        let lookup = entry(&project, "lookup");

        assert!(
            sequence(&lookup, "profiles").contains(&UNEGRESSED.to_owned()),
            "{why:?}"
        );
        assert_eq!(text(&lookup, "network_mode"), "none", "{why:?}");
        assert!(ports(&lookup).is_empty(), "{why:?}");
        assert_eq!(
            project
                .unegressed
                .iter()
                .filter(|(one, _)| one == "lookup")
                .collect::<Vec<_>>(),
            [&("lookup".to_owned(), why)]
        );
        assert_ne!(
            text(&entry(&project, "lookup-egress"), "image"),
            EGRESS,
            "{why:?}"
        );
    }
}
