use std::collections::{BTreeMap, BTreeSet};
use std::net::Ipv4Addr;

use lemonfiber_contract::capabilities::media::serve::CAPABILITY as MEDIA_SERVE;
use lemonfiber_contract::capabilities::proxy::front::CAPABILITY as PROXY_FRONT;

use super::{
    Block, DOOR_ON_MEDIA, DOOR_ON_PROXY, Joins, MEDIA_SUBNET, Member, Named, PASS_ON_PASS,
    PROXY_ON_PROXY, PROXY_SUBNET, Placed, Settled, Topology, derived,
};

const fn member(id: &str) -> Member<'_> {
    Member {
        id,
        stands_for: None,
        confined: false,
        publishes: false,
        inside: None,
        fronts: None,
        egress_for: None,
        egressed: false,
        joins: Joins::Apart,
    }
}

const fn ask<'a>(asker: &'a str, capability: &'a str, reached: &'a str) -> Settled<'a> {
    Settled {
        asker,
        capability,
        reached,
    }
}

fn on(topology: &Topology, id: &str) -> BTreeMap<String, Option<Ipv4Addr>> {
    match topology.placed.get(id) {
        Some(Placed::On(on)) => on.clone(),
        _ => BTreeMap::new(),
    }
}

fn names(topology: &Topology, id: &str) -> Vec<String> {
    on(topology, id).into_keys().collect()
}

fn joined(topology: &Topology) -> BTreeMap<String, BTreeSet<String>> {
    let mut joined: BTreeMap<String, BTreeSet<String>> = topology
        .networks
        .keys()
        .map(|name| (name.clone(), BTreeSet::new()))
        .collect();
    for (id, placed) in &topology.placed {
        if let Placed::On(on) = placed {
            for name in on.keys() {
                joined.entry(name.clone()).or_default().insert(id.clone());
            }
        }
    }
    joined
}

fn spelled(networks: &[(&str, &[&str])]) -> BTreeMap<String, BTreeSet<String>> {
    networks
        .iter()
        .map(|(name, ids)| {
            (
                (*name).to_owned(),
                ids.iter().map(|id| (*id).to_owned()).collect(),
            )
        })
        .collect()
}

fn holds(block: Block, address: Ipv4Addr) -> bool {
    let mask = u32::MAX
        .checked_shl(u32::BITS - u32::from(block.1))
        .unwrap_or(0);
    u32::from(address) & mask == u32::from(block.0) & mask
}

#[test]
fn every_service_that_is_not_confined_has_a_network_of_its_own_with_a_route_off_the_host() {
    let topology = derived(&[member("sonarr")], &[], &[], None, false);
    assert_eq!(names(&topology, "sonarr"), ["own__sonarr"]);
    let own = topology.networks.get("own__sonarr");
    assert!(own.is_some_and(|network| !network.internal && network.masquerade));
}

#[test]
fn a_confined_service_is_on_its_own_network_only_where_it_publishes_and_then_translates_nothing() {
    let quiet = Member {
        confined: true,
        ..member("gate")
    };
    let answering = Member {
        confined: true,
        publishes: true,
        ..member("decline")
    };
    let topology = derived(&[quiet, answering], &[], &[], None, false);
    assert_eq!(topology.placed.get("gate"), Some(&Placed::Nowhere));
    let own = topology.networks.get("own__decline");
    assert!(own.is_some_and(|network| !network.internal && !network.masquerade));
}

#[test]
fn each_settled_ask_is_a_network_of_its_own_joining_the_asker_and_the_reached_alone() {
    let members = [member("seerr"), member("sonarr"), member("radarr")];
    let asks = [
        ask("seerr", "library.curate", "sonarr"),
        ask("seerr", "library.curate", "radarr"),
    ];
    let topology = derived(&members, &asks, &[], None, false);
    assert_eq!(
        names(&topology, "seerr"),
        [
            "ask__seerr__library.curate__radarr",
            "ask__seerr__library.curate__sonarr",
            "own__seerr"
        ]
    );
    assert_eq!(
        names(&topology, "sonarr"),
        ["ask__seerr__library.curate__sonarr", "own__sonarr"]
    );
    assert!(!names(&topology, "radarr").contains(&"ask__seerr__library.curate__sonarr".to_owned()));
    assert!(
        topology
            .networks
            .get("ask__seerr__library.curate__sonarr")
            .is_some_and(|network| network.internal)
    );
}

#[test]
fn an_adapter_and_its_upstream_share_a_network_nothing_else_joins() {
    let adapter = Member {
        confined: true,
        fronts: Some("jellyfin-server"),
        ..member("jellyfin")
    };
    let topology = derived(
        &[adapter, member("jellyfin-server"), member("seerr")],
        &[],
        &[],
        None,
        false,
    );
    assert_eq!(names(&topology, "jellyfin"), ["front__jellyfin"]);
    assert!(names(&topology, "jellyfin-server").contains(&"front__jellyfin".to_owned()));
    assert!(!names(&topology, "seerr").contains(&"front__jellyfin".to_owned()));
}

#[test]
fn a_service_inside_another_has_no_network_and_an_ask_of_it_reaches_its_host() {
    let client = Member {
        inside: Some("gluetun"),
        ..member("qbittorrent")
    };
    let members = [member("gluetun"), client, member("sonarr")];
    let asks = [
        ask("qbittorrent", "network.egress-guard", "gluetun"),
        ask("sonarr", "download.torrent", "qbittorrent"),
    ];
    let topology = derived(&members, &asks, &[], None, false);
    assert_eq!(
        topology.placed.get("qbittorrent"),
        Some(&Placed::Inside("gluetun".to_owned()))
    );
    assert!(
        names(&topology, "gluetun").contains(&"ask__sonarr__download.torrent__gluetun".to_owned())
    );
    assert!(
        !topology
            .networks
            .keys()
            .any(|name| name.contains("egress-guard"))
    );
}

#[test]
fn a_link_by_name_joins_the_service_it_names() {
    let topology = derived(
        &[member("homepage"), member("sonarr")],
        &[],
        &[Named {
            by: "homepage",
            to: "sonarr",
        }],
        None,
        false,
    );
    assert!(names(&topology, "homepage").contains(&"link__homepage__sonarr".to_owned()));
    assert!(names(&topology, "sonarr").contains(&"link__homepage__sonarr".to_owned()));
}

#[test]
fn the_door_holds_fixed_addresses_on_its_asks_of_the_proxy_and_the_media_server() {
    let door = Member {
        confined: true,
        publishes: true,
        ..member("door")
    };
    let members = [door, member("caddy"), member("jellyfin")];
    let asks = [
        ask("door", PROXY_FRONT, "caddy"),
        ask("door", MEDIA_SERVE, "jellyfin"),
    ];
    let topology = derived(&members, &asks, &[], Some("door"), false);
    let door_on = on(&topology, "door");
    assert_eq!(
        door_on.get("ask__door__proxy.front__caddy"),
        Some(&Some(DOOR_ON_PROXY))
    );
    assert_eq!(
        door_on.get("ask__door__media.serve__jellyfin"),
        Some(&Some(DOOR_ON_MEDIA))
    );
    assert_eq!(
        on(&topology, "caddy").get("ask__door__proxy.front__caddy"),
        Some(&Some(PROXY_ON_PROXY))
    );
    assert_eq!(
        on(&topology, "jellyfin").get("ask__door__media.serve__jellyfin"),
        Some(&None)
    );
    assert!(
        topology
            .networks
            .get("ask__door__media.serve__jellyfin")
            .and_then(|network| network.fixed)
            .is_some_and(|subnet| subnet == MEDIA_SUBNET)
    );
    assert!(
        topology
            .networks
            .get("ask__door__proxy.front__caddy")
            .and_then(|network| network.fixed)
            .is_some_and(|subnet| subnet == PROXY_SUBNET)
    );
    let unguarded = derived(&members, &asks, &[], None, false);
    assert!(
        unguarded
            .networks
            .values()
            .all(|network| network.fixed.is_none())
    );
}

/// An ask reaching the proxy and the adapter in front of it is one network, the proxy's,
/// holding the fixed subnet once and both services on it; an adapter reached alone keeps
/// a network of its own.
#[test]
fn an_ask_reaching_an_adapter_beside_its_upstream_is_the_upstreams_network_alone() {
    let door = Member {
        confined: true,
        publishes: true,
        ..member("door")
    };
    let adapter = Member {
        fronts: Some("caddy"),
        ..member("caddy-adapter")
    };
    let members = [door, member("caddy"), adapter];
    let asks = [
        ask("door", PROXY_FRONT, "caddy"),
        ask("door", PROXY_FRONT, "caddy-adapter"),
    ];
    let topology = derived(&members, &asks, &[], Some("door"), false);

    let fixed: Vec<&String> = topology
        .networks
        .iter()
        .filter(|(_, network)| network.fixed == Some(PROXY_SUBNET))
        .map(|(name, _)| name)
        .collect();
    assert_eq!(fixed, ["ask__door__proxy.front__caddy"]);
    assert_eq!(
        on(&topology, "caddy-adapter").get("ask__door__proxy.front__caddy"),
        Some(&None)
    );
    assert_eq!(
        on(&topology, "caddy").get("ask__door__proxy.front__caddy"),
        Some(&Some(PROXY_ON_PROXY))
    );

    let alone = derived(
        &members,
        &[ask("door", PROXY_FRONT, "caddy-adapter")],
        &[],
        None,
        false,
    );
    assert!(names(&alone, "door").contains(&"ask__door__proxy.front__caddy-adapter".to_owned()));
}

/// The guard passes a request on to the media server itself, so one an adapter fronts is on
/// the network of the guard's ask beside its adapter, which nothing else joins, and any
/// other service asking the same reaches the adapter alone.
#[test]
fn the_guard_reaches_the_media_server_an_adapter_fronts_and_no_other_asker_does() {
    let door = Member {
        confined: true,
        publishes: true,
        ..member("door")
    };
    let adapter = Member {
        confined: true,
        fronts: Some("library"),
        ..member("library-adapter")
    };
    let members = [door, member("library"), adapter, member("reader")];
    let asks = [
        ask("door", MEDIA_SERVE, "library-adapter"),
        ask("reader", MEDIA_SERVE, "library-adapter"),
    ];
    let guards = "ask__door__media.serve__library-adapter".to_owned();
    let readers = "ask__reader__media.serve__library-adapter".to_owned();
    let everyone = |topology: &Topology, network: &str| {
        joined(topology)
            .remove(network)
            .unwrap_or_default()
            .into_iter()
            .collect::<Vec<_>>()
    };

    let topology = derived(&members, &asks, &[], Some("door"), false);
    assert_eq!(
        everyone(&topology, &guards),
        ["door", "library", "library-adapter"]
    );
    assert_eq!(on(&topology, "library").get(&guards), Some(&None));
    assert_eq!(
        on(&topology, "door").get(&guards),
        Some(&Some(DOOR_ON_MEDIA))
    );
    assert_eq!(everyone(&topology, &readers), ["library-adapter", "reader"]);

    let unguarded = derived(&members, &asks, &[], None, false);
    assert_eq!(everyone(&unguarded, &guards), ["door", "library-adapter"]);
}

#[test]
fn no_network_joins_services_that_no_rule_joins() {
    let adapter = Member {
        confined: true,
        fronts: Some("jellyfin-server"),
        ..member("jellyfin")
    };
    let client = Member {
        inside: Some("gluetun"),
        ..member("qbittorrent")
    };
    let quiet = Member {
        confined: true,
        ..member("gate")
    };
    let members = [
        member("seerr"),
        member("sonarr"),
        member("jellyfin-server"),
        adapter,
        member("gluetun"),
        client,
        quiet,
    ];
    let asks = [
        ask("seerr", "library.curate", "sonarr"),
        ask("seerr", MEDIA_SERVE, "jellyfin"),
        ask("sonarr", "download.torrent", "qbittorrent"),
        ask("qbittorrent", "network.egress-guard", "gluetun"),
    ];
    let links = [Named {
        by: "sonarr",
        to: "qbittorrent",
    }];
    let topology = derived(&members, &asks, &links, None, false);
    assert_eq!(
        joined(&topology),
        spelled(&[
            ("ask__seerr__library.curate__sonarr", &["seerr", "sonarr"]),
            ("ask__seerr__media.serve__jellyfin", &["jellyfin", "seerr"]),
            (
                "ask__sonarr__download.torrent__gluetun",
                &["gluetun", "sonarr"]
            ),
            ("front__jellyfin", &["jellyfin", "jellyfin-server"]),
            ("link__sonarr__gluetun", &["gluetun", "sonarr"]),
            ("own__gluetun", &["gluetun"]),
            ("own__jellyfin-server", &["jellyfin-server"]),
            ("own__seerr", &["seerr"]),
            ("own__sonarr", &["sonarr"]),
        ])
    );
    assert_eq!(topology.placed.get("gate"), Some(&Placed::Nowhere));
}

#[test]
fn a_link_by_name_within_one_network_namespace_is_no_network() {
    let client = Member {
        inside: Some("gluetun"),
        ..member("qbittorrent")
    };
    let topology = derived(
        &[member("gluetun"), client],
        &[],
        &[Named {
            by: "qbittorrent",
            to: "gluetun",
        }],
        None,
        false,
    );
    assert_eq!(names(&topology, "gluetun"), ["own__gluetun"]);
    assert_eq!(topology.networks.len(), 1);
}

#[test]
fn the_door_holds_no_fixed_address_on_an_ask_of_anything_else() {
    let members = [member("door"), member("tinyauth")];
    let asks = [ask("door", "identity.source", "tinyauth")];
    let topology = derived(&members, &asks, &[], Some("door"), false);
    assert_eq!(
        on(&topology, "door").get("ask__door__identity.source__tinyauth"),
        Some(&None)
    );
    assert!(
        topology
            .networks
            .values()
            .all(|network| network.fixed.is_none())
    );
}

#[test]
fn each_fixed_address_lies_in_its_subnet_where_the_engine_hands_out_no_other() {
    for (subnet, addresses) in [
        (PROXY_SUBNET, &[DOOR_ON_PROXY, PROXY_ON_PROXY][..]),
        (MEDIA_SUBNET, &[DOOR_ON_MEDIA][..]),
    ] {
        assert!(holds(subnet.whole, subnet.handed_out.0));
        assert!(subnet.handed_out.1 > subnet.whole.1);
        for address in addresses {
            assert!(holds(subnet.whole, *address), "{address}");
            assert!(!holds(subnet.handed_out, *address), "{address}");
        }
    }
    assert!(!holds(PROXY_SUBNET.whole, MEDIA_SUBNET.whole.0));
    assert!(!holds(MEDIA_SUBNET.whole, PROXY_SUBNET.whole.0));
}

#[test]
fn two_different_asks_never_spell_one_network() {
    let members = [member("komga-server"), member("komga"), member("z")];
    let asks = [
        ask("komga-server", "x.y", "z"),
        ask("komga", "server-x.y", "z"),
    ];
    let topology = derived(&members, &asks, &[], None, false);
    let asked: Vec<&String> = topology
        .networks
        .keys()
        .filter(|name| name.starts_with("ask"))
        .collect();
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert_eq!(super::named(&["a_b", "c"]), "a_5f_b__c");
    assert_ne!(super::named(&["a", "b__c"]), super::named(&["a__b", "c"]));
}

#[test]
fn the_pass_service_shares_one_network_with_the_guard_and_nothing_else() {
    let door = Member {
        confined: true,
        publishes: true,
        ..member("door")
    };
    let pass = Member {
        confined: true,
        ..member(crate::pass::SERVICE)
    };
    let members = [door, pass, member("caddy")];
    let asks = [ask("door", PROXY_FRONT, "caddy")];

    let guarded = derived(&members, &asks, &[], Some("door"), true);
    let unguarded = derived(&members, &asks, &[], None, true);
    let unrun = derived(&members, &asks, &[], Some("door"), false);
    assert!(
        !unrun.networks.contains_key("pass__door"),
        "a service that only shares the pass service's id joined the guard"
    );
    assert_eq!(unrun.pass(), None);

    assert_eq!(
        on(&guarded, crate::pass::SERVICE),
        BTreeMap::from([("pass__door".to_owned(), Some(PASS_ON_PASS))])
    );
    assert_eq!(on(&guarded, "door").get("pass__door"), Some(&None));
    assert_eq!(
        joined(&guarded).get("pass__door"),
        Some(&BTreeSet::from([
            "door".to_owned(),
            crate::pass::SERVICE.to_owned()
        ]))
    );
    assert!(
        guarded
            .networks
            .get("pass__door")
            .is_some_and(|network| network.internal && !network.masquerade)
    );
    assert_eq!(
        guarded.pass(),
        Some(std::net::SocketAddr::from((
            PASS_ON_PASS,
            crate::pass::PORT
        )))
    );
    assert_eq!(unguarded.pass(), None);
    assert!(!unguarded.networks.contains_key("pass__door"));
}

#[test]
fn an_egress_service_alone_reaches_off_the_host_and_shares_one_network_with_what_it_carries() {
    let gate = Member {
        confined: true,
        publishes: true,
        ..member("request-gate")
    };
    let egress = Member {
        confined: true,
        egress_for: Some("request-gate"),
        ..member("request-gate-egress")
    };
    let topology = derived(
        &[gate, egress, member("seerr")],
        &[ask("seerr", "request.gate", "request-gate")],
        &[],
        None,
        false,
    );

    let own_gate = topology.networks.get("own__request-gate");
    assert!(own_gate.is_some_and(|network| !network.internal && !network.masquerade));
    let own_egress = topology.networks.get("own__request-gate-egress");
    assert!(own_egress.is_some_and(|network| !network.internal && network.masquerade));
    let carrying = topology
        .networks
        .get("egress__request-gate__request-gate-egress");
    assert!(carrying.is_some_and(|network| network.internal));
    assert_eq!(
        on(&topology, "request-gate-egress")
            .into_keys()
            .collect::<BTreeSet<_>>(),
        BTreeSet::from([
            "own__request-gate-egress".to_owned(),
            "egress__request-gate__request-gate-egress".to_owned(),
        ])
    );
    assert!(
        on(&topology, "request-gate").contains_key("egress__request-gate__request-gate-egress")
    );
    assert!(!on(&topology, "seerr").contains_key("egress__request-gate__request-gate-egress"));
}

#[test]
fn a_service_declaring_egress_is_given_no_route_off_the_host_whatever_its_posture() {
    let seerr = Member {
        publishes: true,
        egressed: true,
        ..member("seerr")
    };
    let egress = Member {
        confined: true,
        egress_for: Some("seerr"),
        ..member("seerr-egress")
    };
    let topology = derived(&[seerr, egress], &[], &[], None, false);

    let own = topology.networks.get("own__seerr");
    assert!(own.is_some_and(|network| !network.internal && !network.masquerade));
    assert!(
        topology
            .networks
            .get("own__seerr-egress")
            .is_some_and(|network| network.masquerade)
    );
    assert_eq!(
        on(&topology, "seerr").into_keys().collect::<BTreeSet<_>>(),
        BTreeSet::from([
            "own__seerr".to_owned(),
            "egress__seerr__seerr-egress".to_owned(),
        ])
    );
}

#[test]
fn a_service_declaring_egress_that_publishes_nothing_is_on_no_network_but_its_egress() {
    let seerr = Member {
        egressed: true,
        ..member("seerr")
    };
    let egress = Member {
        confined: true,
        egress_for: Some("seerr"),
        ..member("seerr-egress")
    };
    let topology = derived(&[seerr, egress], &[], &[], None, false);

    assert!(!topology.networks.contains_key("own__seerr"));
    assert_eq!(
        on(&topology, "seerr").into_keys().collect::<BTreeSet<_>>(),
        BTreeSet::from(["egress__seerr__seerr-egress".to_owned()])
    );
}

#[test]
fn a_plugins_joined_siblings_share_one_network_and_reach_nothing_else() {
    let app = Member {
        publishes: true,
        joins: Joins::Joining("trackarr"),
        ..member("trackarr")
    };
    let tracker = Member {
        publishes: true,
        joins: Joins::Joining("trackarr"),
        ..member("trackarr-tracker")
    };
    let database = Member {
        joins: Joins::Joined("trackarr"),
        ..member("trackarr-postgres")
    };
    let topology = derived(
        &[app, tracker, database, member("sonarr")],
        &[],
        &[],
        None,
        false,
    );

    assert!(
        topology
            .networks
            .get("joins__trackarr")
            .is_some_and(|network| network.internal)
    );
    assert_eq!(names(&topology, "trackarr-postgres"), ["joins__trackarr"]);
    assert!(names(&topology, "trackarr").contains(&"joins__trackarr".to_owned()));
    assert!(names(&topology, "trackarr").contains(&"own__trackarr".to_owned()));
    assert!(topology.beside("trackarr").contains("trackarr-tracker"));
    assert!(topology.beside("trackarr-postgres").contains("trackarr"));
    assert!(!topology.beside("sonarr").contains("trackarr-postgres"));
}

#[test]
fn a_joined_sibling_has_no_route_off_the_host_whatever_its_posture() {
    let database = Member {
        joins: Joins::Joined("trackarr"),
        ..member("trackarr-postgres")
    };
    let topology = derived(&[database], &[], &[], None, false);

    assert!(!topology.networks.contains_key("own__trackarr-postgres"));
    assert!(topology.networks.values().all(|network| network.internal));
}

/// Whatever runs in a namespace, however many services deep, joins networks through the one
/// service holding it, and is reached beside whatever shares one with that service.
#[test]
fn a_service_inside_one_inside_another_joins_networks_through_the_one_holding_the_namespace() {
    let fence = Member {
        stands_for: Some("tunnel"),
        publishes: true,
        confined: true,
        ..member("tunnel-fence")
    };
    let tunnel = Member {
        inside: Some("tunnel-fence"),
        ..member("tunnel")
    };
    let client = Member {
        inside: Some("tunnel"),
        ..member("client")
    };
    let topology = derived(
        &[member("sonarr"), tunnel, client, fence],
        &[ask("client", "library.curate", "sonarr")],
        &[],
        None,
        false,
    );
    let shared = "ask__tunnel__library.curate__sonarr".to_owned();

    assert_eq!(
        names(&topology, "tunnel-fence"),
        [shared.clone(), "own__tunnel".to_owned()]
    );
    assert!(names(&topology, "sonarr").contains(&shared));
    assert_eq!(topology.namespace("client"), Some("tunnel-fence"));
    assert_eq!(topology.namespace("sonarr"), None);
    assert_eq!(
        topology.beside("sonarr"),
        BTreeSet::from(["client", "tunnel", "tunnel-fence"].map(str::to_owned))
    );
}
