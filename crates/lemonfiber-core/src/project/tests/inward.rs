//! A service held inside the stack: run inside a fence holding only what is inside its own
//! networks, handed each one's subnet and gateway, resolving names as written, and held
//! back where any of them was not answered.

use lemonfiber_manifest::container::inside::{Decided, Internal};
use std::collections::{BTreeMap, BTreeSet};

use lemonfiber_manifest::container::Network;
use serde_norway::Value as Yaml;

use super::super::{generated, Project, Reading, UNFENCED};
use super::{carried, entry, environment, ports, sequence, text};
use crate::fence::{expected, Answered, Unfenced};
use crate::plugin::Installed;
use crate::test_support::fencing::{settled, HOST, IMAGE as FENCE};
use crate::test_support::{a_placed, an_installed};
use crate::topology::Placed;
use crate::wiring::Chosen;

fn held_inside(id: &str) -> Installed {
    let mut dashboard = a_placed(id, &[], Some(4000));
    dashboard.fields.network = Some(Network {
        internal: Internal::Declared(true),
        ..Network::default()
    });
    an_installed(id, vec![dashboard])
}

fn written(installed: &[Installed], networks: &BTreeMap<String, Answered>) -> Project {
    generated(
        &carried(),
        installed,
        &Chosen::read(None),
        &Reading {
            fence: Some(FENCE),
            host: &HOST,
            networks,
            nftables: true,
            ..Reading::bare()
        },
    )
}

/// Each network the fence `fence` joins in `project`, as `networks` answers it.
fn joined<'n>(
    project: &Project,
    fence: &str,
    networks: &'n BTreeMap<String, Answered>,
) -> Vec<&'n Answered> {
    let Some(Placed::On(on)) = project.topology.placed.get(fence) else {
        return Vec::new();
    };
    on.keys()
        .filter_map(|network| networks.get(network))
        .collect()
}

#[test]
fn a_service_held_inside_the_stack_runs_in_a_fence_handed_its_networks_resolving_names_as_written()
{
    let installed = [held_inside("dashy")];
    let networks = expected(&written(&installed, &BTreeMap::new()).topology);
    let project = written(&installed, &networks);
    let handed = joined(&project, "dashy-fence", &networks);
    assert!(!handed.is_empty());
    let dashy = entry(&project, "dashy");
    let fence = entry(&project, "dashy-fence");

    assert!(project.unfenced.is_empty());
    assert_eq!(text(&dashy, "network_mode"), "service:dashy-fence");
    assert_eq!(sequence(&fence, "command"), ["stack"]);
    assert_eq!(sequence(&fence, "dns_search"), ["."]);
    let gateways: BTreeSet<std::net::IpAddr> = handed.iter().map(|one| one.gateway).collect();
    assert_eq!(
        environment(&fence, crate::fence::NETWORKS),
        crate::fence::networks(handed)
    );
    assert_eq!(
        environment(&fence, crate::fence::HOST_ADDRESSES),
        crate::fence::addresses(&gateways.into_iter().collect::<Vec<_>>())
    );
}

/// Of the engine's host's addresses, a fence holding its service inside the stack is handed
/// each inside one of its networks and none outside them, which its rules refuse anyway.
#[test]
fn a_fence_holding_its_service_inside_is_handed_the_hosts_addresses_inside_its_networks() {
    let of = |subnet: &str, gateway: &str| {
        let Some(network) = Answered::of(subnet, gateway, "id") else {
            unreachable!("{subnet} holds {gateway}");
        };
        network
    };
    let four = of("10.80.0.0/29", "10.80.0.1");
    let six = of("fd00:80::/64", "fd00:80::1");
    let host: Vec<std::net::IpAddr> = [
        "203.0.113.7",
        "10.80.0.5",
        "10.80.0.9",
        "fd00:80::9",
        "fe80::1",
    ]
    .iter()
    .filter_map(|one| one.parse().ok())
    .collect();

    let handed = crate::fence::barred(&host, &[&four, &six]);

    assert_eq!(
        crate::fence::addresses(&handed),
        "10.80.0.1,10.80.0.5,fd00:80::1,fd00:80::9"
    );
}

/// A plugin whose tracker is held inside the stack and joins the database and the cache
/// its application joins too.
fn sealed_tracker() -> Installed {
    let mut app = a_placed("tracklog", &[], Some(3000));
    app.fields.joins = vec!["tracklog-postgres".to_owned(), "tracklog-redis".to_owned()];
    let mut tracker = a_placed("tracklog-tracker", &[], Some(8080));
    tracker.fields.joins = app.fields.joins.clone();
    tracker.fields.network = Some(Network {
        internal: Internal::Declared(true),
        ..Network::default()
    });
    an_installed(
        "tracklog",
        vec![
            app,
            tracker,
            a_placed("tracklog-postgres", &[], None),
            a_placed("tracklog-redis", &[], None),
        ],
    )
}

#[test]
fn a_service_held_inside_the_stack_that_joins_siblings_has_its_fence_on_their_network_passing_their_names(
) {
    let installed = [sealed_tracker()];
    let networks = expected(&written(&installed, &BTreeMap::new()).topology);
    assert!(networks.contains_key("joins__tracklog"), "{networks:?}");
    let project = written(&installed, &networks);
    let tracker = entry(&project, "tracklog-tracker");
    let fence = entry(&project, "tracklog-tracker-fence");

    assert!(project.unfenced.is_empty());
    assert_eq!(
        text(&tracker, "network_mode"),
        "service:tracklog-tracker-fence"
    );
    let shared = fence
        .get("networks")
        .and_then(Yaml::as_mapping)
        .and_then(|networks| networks.get("joins__tracklog"))
        .cloned()
        .unwrap_or_default();
    assert!(sequence(&shared, "aliases").contains(&"tracklog-tracker".to_owned()));
    assert_eq!(
        environment(&fence, crate::fence::NETWORKS),
        crate::fence::networks(joined(&project, "tracklog-tracker-fence", &networks))
    );
    let names = environment(&fence, crate::fence::NAMES);
    let names: Vec<&str> = names.split(',').collect();
    for sibling in ["tracklog", "tracklog-postgres", "tracklog-redis"] {
        assert!(names.contains(&sibling), "{sibling} in {names:?}");
    }
    assert!(ports(&tracker).is_empty());
    assert!(
        ports(&fence)
            .iter()
            .any(|written| written.ends_with(":8080")),
        "{:?}",
        ports(&fence)
    );
}

#[test]
fn a_service_held_inside_the_stack_whose_networks_were_not_answered_is_held_back() {
    let project = written(&[held_inside("dashy")], &BTreeMap::new());

    assert!(project
        .unfenced
        .contains(&("dashy".to_owned(), Unfenced::Unread)));
    assert!(project
        .unfenced
        .iter()
        .all(|(_, why)| *why == Unfenced::Unread));
    let dashy = entry(&project, "dashy");
    assert_eq!(sequence(&dashy, "profiles"), [UNFENCED]);
    assert_eq!(text(&dashy, "network_mode"), "none");
    assert!(entry(&project, "dashy-fence").is_null());
}

#[test]
fn a_fenced_service_keeps_its_outward_fence_with_no_networks_handed() {
    let mut solver = a_placed("solver", &[], Some(18191));
    solver.fields.network = Some(Network {
        fenced: true,
        ..Network::default()
    });
    let project = written(&[an_installed("solver", vec![solver])], &BTreeMap::new());
    let fence = entry(&project, "solver-fence");

    assert!(sequence(&fence, "command").is_empty());
    assert!(fence.get("dns_search").is_none());
    assert_eq!(environment(&fence, crate::fence::NETWORKS), "");
    assert_eq!(environment(&fence, crate::fence::NAMES), "");
}

/// Nothing sharing the namespace of a service held inside the stack holds what marks a
/// socket: every entry running inside its fence's network, and every entry inside one of
/// those, is written with neither `NET_ADMIN` nor `NET_RAW`, which the fence alone holds.
#[test]
fn no_entry_sharing_a_stack_only_namespace_but_the_fence_can_mark_a_socket() {
    let installed = [held_inside("dashy")];
    let project = settled(|networks| written(&installed, networks));
    let mut sharing = vec!["dashy-fence".to_owned()];
    let mut at = 0;
    while let Some(host) = sharing.get(at).cloned() {
        sharing.extend(
            project
                .topology
                .placed
                .iter()
                .filter(|(_, placed)| matches!(placed, Placed::Inside(inside) if *inside == host))
                .map(|(id, _)| id.clone()),
        );
        at += 1;
    }
    assert!(sharing.contains(&"dashy".to_owned()), "{sharing:?}");
    for id in &sharing {
        let granted = sequence(&entry(&project, id), "cap_add");
        let marking: Vec<&String> = granted
            .iter()
            .filter(|cap| *cap == "NET_RAW" || (*cap == "NET_ADMIN" && id != "dashy-fence"))
            .collect();
        assert!(marking.is_empty(), "{id} holds {marking:?}");
    }
    assert_eq!(
        sequence(&entry(&project, "dashy-fence"), "cap_add"),
        ["NET_ADMIN"]
    );
}

/// The setting deciding whether [`decided`] is held inside.
const STAY: &str = "dashy:stay-inside";

/// A plugin whose service a setting holds inside the stack.
fn decided() -> Installed {
    let mut installed = held_inside("dashy");
    for placed in &mut installed.services {
        placed.fields.network = Some(Network {
            internal: Internal::Decided(Decided {
                setting: STAY.to_owned(),
                description: "Whether it stays.".to_owned(),
                on: "It stays.".to_owned(),
                off: "It goes.".to_owned(),
            }),
            ..Network::default()
        });
    }
    installed
}

/// The project holding `installed` with [`STAY`] at `value`, on an engine shown to hold a
/// fence's rules where `held`.
fn settled_at(installed: Installed, value: Option<&str>, held: bool) -> Project {
    generated(
        &carried(),
        &[installed],
        &Chosen::read(None),
        &Reading {
            fence: Some(FENCE),
            host: &HOST,
            nftables: held,
            setting: &|name| value.filter(|_| name == STAY).map(str::to_owned),
            ..Reading::bare()
        },
    )
}

#[test]
fn a_service_a_setting_lets_go_is_written_as_one_declaring_no_network() {
    let mut plain = decided();
    for placed in &mut plain.services {
        placed.fields.network = None;
    }
    let written = settled_at(plain, None, true).text;

    for value in [None, Some("off")] {
        assert_eq!(
            settled_at(decided(), value, true).text,
            written,
            "{value:?}"
        );
    }
    assert_ne!(settled_at(decided(), Some("on"), true).text, written);
}

#[test]
fn a_service_a_setting_holds_that_no_fence_can_be_written_for_names_that_setting() {
    let project = settled_at(decided(), Some("on"), false);

    assert!(project
        .unfenced
        .contains(&("dashy".to_owned(), Unfenced::Unheld)));
    assert_eq!(
        project.released_by,
        BTreeMap::from([("dashy".to_owned(), STAY.to_owned())])
    );
    let mut confined = decided();
    for placed in &mut confined.services {
        placed.fields.posture = lemonfiber_manifest::container::Posture::Confined;
    }
    let confined = settled_at(confined, Some("on"), false);
    assert!(confined.unfenced.iter().any(|(id, _)| id == "dashy"));
    assert!(confined.released_by.is_empty());
}
