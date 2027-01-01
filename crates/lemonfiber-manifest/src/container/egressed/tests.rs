use super::super::tests::{NONE, plain, wrong};
use super::super::{Network, Reached};
use super::{Egress, Host, Opens, is_host, stands_for};

/// TMDB's API, which Seerr always reaches.
const TMDB: &str = "api.themoviedb.org";

/// `TheTVDB`'s API, which Seerr reaches once its switch is on.
const TVDB: &str = "api4.thetvdb.com";

fn host(name: &str, read_from: &[&str]) -> Host {
    Host {
        host: name.to_owned(),
        read_from: read_from.iter().map(|place| (*place).to_owned()).collect(),
    }
}

fn opens(name: &str, hosts: Vec<Host>, settings: &[&str], plex_link: Option<&str>) -> Opens {
    Opens {
        name: name.to_owned(),
        hosts,
        settings: settings
            .iter()
            .map(|setting| (*setting).to_owned())
            .collect(),
        plex_link: plex_link.map(str::to_owned),
    }
}

/// Every rule the egress `declared` breaks, as `where: what`.
fn broken(declared: &Egress) -> Vec<String> {
    let none = NONE;
    let mut container = plain(&none);
    container.egress = Some(declared);
    wrong(&container)
        .into_iter()
        .filter(|said| said.starts_with("service jellyfin.egress"))
        .collect()
}

#[test]
fn a_host_is_a_lowercase_dns_name_of_at_least_two_labels() {
    for good in [
        "plex.tv",
        TMDB,
        "discover.provider.plex.tv",
        "raw-1.githubusercontent.com",
        "a.b",
    ] {
        assert!(is_host(good), "{good}");
    }
    for bad in [
        "",
        "localhost",
        "Plex.tv",
        "plex.tv.",
        ".plex.tv",
        "plex..tv",
        "-plex.tv",
        "plex-.tv",
        "10.0.0.1",
        "plex.tv:443",
        "plex_tv.com",
        "*.plex.tv",
        &format!("{}.tv", "a".repeat(64)),
        &format!("{}.tv", vec!["a".repeat(60); 5].join(".")),
    ] {
        assert!(!is_host(bad), "{bad}");
    }
}

#[test]
fn a_well_declared_egress_breaks_nothing() {
    let declared = Egress {
        hosts: vec![host(TMDB, &["server/api/themoviedb/index.ts:186"])],
        opens: vec![
            opens(
                "Plex sign-in",
                vec![host("plex.tv", &["server/routes/auth.ts:90"])],
                &[],
                Some("owner"),
            ),
            opens(
                "TheTVDB metadata",
                vec![host(TVDB, &["server/api/tvdb/index.ts:29"])],
                &["jellyfin:tvdb"],
                None,
            ),
        ],
        read_at: Some("v3.5.2".to_owned()),
    };

    assert_eq!(broken(&declared), Vec::<String>::new());
    assert_eq!(
        declared.every_host().into_iter().collect::<Vec<_>>(),
        [TMDB, TVDB, "plex.tv"]
    );
}

#[test]
fn every_host_list_is_held_to_names_read_from_somewhere_each_named_once() {
    let declared = Egress {
        hosts: vec![
            host("localhost", &["server/a.ts:1"]),
            host("plex.tv", &["server/a.ts:1"]),
            host("plex.tv", &["server/b.ts:2"]),
            host(TMDB, &[]),
            host(
                "image.tmdb.org",
                &[
                    "/abs/a.ts:1",
                    "server/a.ts",
                    "server/a.ts:0",
                    "a/../b.ts:3",
                    "server/a.ts:07",
                ],
            ),
        ],
        opens: vec![opens(
            "Ratings",
            vec![
                host("api.radarr.video", &["r.ts:1"]),
                host("api.radarr.video", &["r.ts:2"]),
            ],
            &["jellyfin:ratings"],
            None,
        )],
        read_at: None,
    };

    let said = broken(&declared);

    for expected in [
        "service jellyfin.egress.hosts: names localhost, which is not a lowercase DNS name of at least two labels",
        "service jellyfin.egress.hosts: names plex.tv twice",
        "service jellyfin.egress.hosts: names api.themoviedb.org with no place it is read from",
        "service jellyfin.egress.hosts: reads image.tmdb.org from /abs/a.ts:1, which is not a path:line in the service's source",
        "service jellyfin.egress.hosts: reads image.tmdb.org from server/a.ts, which is not a path:line in the service's source",
        "service jellyfin.egress.hosts: reads image.tmdb.org from server/a.ts:0, which is not a path:line in the service's source",
        "service jellyfin.egress.hosts: reads image.tmdb.org from a/../b.ts:3, which is not a path:line in the service's source",
        "service jellyfin.egress.hosts: reads image.tmdb.org from server/a.ts:07, which is not a path:line in the service's source",
        "service jellyfin.egress.opens[0].hosts: names api.radarr.video twice",
    ] {
        assert!(
            said.iter().any(|line| line == expected),
            "{expected}\n{said:#?}"
        );
    }
    assert_eq!(said.len(), 9, "{said:#?}");
}

#[test]
fn each_opens_names_a_feature_and_is_opened_by_exactly_one_condition_of_its_own() {
    let one = |name: &str, settings: &[&str], plex_link: Option<&str>| Egress {
        hosts: Vec::new(),
        opens: vec![opens(
            name,
            vec![host("plex.tv", &["a.ts:1"])],
            settings,
            plex_link,
        )],
        read_at: None,
    };

    for (declared, expected) in [
        (
            one("Plex", &[], None),
            "service jellyfin.egress.opens[0]: names neither settings nor plex_link, and is opened by exactly one",
        ),
        (
            one("Plex", &["jellyfin:plex"], Some("owner")),
            "service jellyfin.egress.opens[0]: names both settings and plex_link, and is opened by exactly one",
        ),
        (
            one("Plex", &[], Some("claimed")),
            "service jellyfin.egress.opens[0].plex_link: is claimed, and a Plex link mode is one of [\"managed\", \"owner\", \"fronted\"]",
        ),
        (
            one("Plex", &["seerr:plex"], None),
            "service jellyfin.egress.opens[0].settings: names seerr:plex, which is not written jellyfin:<name> in its own namespace",
        ),
        (
            one("Plex", &["jellyfin:"], None),
            "service jellyfin.egress.opens[0].settings: names jellyfin:, which is not written jellyfin:<name> in its own namespace",
        ),
        (
            one("Plex", &["jellyfin:plex", "jellyfin:plex"], None),
            "service jellyfin.egress.opens[0].settings: names jellyfin:plex twice",
        ),
        (
            one(" ", &["jellyfin:plex"], None),
            "service jellyfin.egress.opens[0]: names no feature",
        ),
    ] {
        assert_eq!(broken(&declared), [expected]);
    }
    let empty = Egress {
        hosts: Vec::new(),
        opens: vec![opens("Plex", Vec::new(), &[], Some("owner"))],
        read_at: None,
    };
    assert_eq!(
        broken(&empty),
        ["service jellyfin.egress.opens[0]: opens no host"]
    );
}

#[test]
fn an_egress_is_its_services_only_way_out_so_no_other_network_is_declared_beside_it() {
    let declared = Egress {
        hosts: vec![host("plex.tv", &["a.ts:1"])],
        opens: Vec::new(),
        read_at: None,
    };
    for (network, said) in [
        (
            Network {
                via: Some("network.egress-guard".to_owned()),
                ..Network::default()
            },
            "network.via",
        ),
        (
            Network {
                fenced: true,
                ..Network::default()
            },
            "network.fenced",
        ),
        (
            Network {
                internal: true,
                ..Network::default()
            },
            "network.internal",
        ),
        (
            Network {
                egress_for: Some("plex".to_owned()),
                fenced: true,
                ..Network::default()
            },
            "network.egress_for",
        ),
    ] {
        let none = NONE;
        let mut container = plain(&none);
        container.egress = Some(&declared);
        container.network = Some(&network);

        let expected = format!(
            "service jellyfin.egress: is declared beside {said}, and its egress is its only way out"
        );
        assert!(
            wrong(&container).contains(&expected),
            "{expected}\n{:#?}",
            wrong(&container)
        );
    }
}

#[test]
fn a_host_that_is_or_is_under_a_special_use_name_is_refused_naming_that_name() {
    for (named, under) in [
        ("nas.local", "local"),
        ("router.lan", "lan"),
        ("printer.home.arpa", "home.arpa"),
        ("home.arpa", "home.arpa"),
        ("1.0.0.10.in-addr.arpa", "arpa"),
        ("db.internal", "internal"),
        ("host.docker.internal", "internal"),
        ("app.localhost", "localhost"),
        ("box.localdomain", "localdomain"),
        ("seerr.test", "test"),
        ("seerr.invalid", "invalid"),
        ("www.example", "example"),
        ("hidden.onion", "onion"),
    ] {
        let declared = Egress {
            hosts: Vec::new(),
            opens: vec![opens(
                "Ratings",
                vec![host(named, &["a.ts:1"])],
                &["jellyfin:ratings"],
                None,
            )],
            read_at: None,
        };

        assert_eq!(
            broken(&declared),
            [format!(
                "service jellyfin.egress.opens[0].hosts: names {named}, under the special-use name {under}, which names nothing outside the machine"
            )]
        );
    }
    for outside in [
        "plex.tv",
        "example.com",
        "localhost.example.org",
        "api.notlocal",
    ] {
        let declared = Egress {
            hosts: vec![host(outside, &["a.ts:1"])],
            opens: Vec::new(),
            read_at: None,
        };

        assert_eq!(broken(&declared), Vec::<String>::new(), "{outside}");
    }
}

#[test]
fn nothing_of_a_service_declaring_egress_is_published_so_no_contract_or_loopback_port_is_beside_it()
{
    let declared = Egress {
        hosts: vec![host("plex.tv", &["a.ts:1"])],
        opens: Vec::new(),
        read_at: None,
    };
    for (reached, said) in [
        (
            Reached {
                speaks: true,
                ..Reached::default()
            },
            "speaks, whose contract port is published on the host",
        ),
        (
            Reached {
                binds: true,
                loopback: true,
                ..Reached::default()
            },
            "a port bound to loopback, which only this machine reaches",
        ),
    ] {
        let none = NONE;
        let mut container = plain(&none);
        container.egress = Some(&declared);
        container.reached = reached;

        let expected = format!(
            "service jellyfin.egress: is declared beside {said}, and nothing of a service declaring egress is published on the host"
        );
        assert!(
            wrong(&container).contains(&expected),
            "{expected}\n{:#?}",
            wrong(&container)
        );
    }
    let none = NONE;
    let mut household = plain(&none);
    household.egress = Some(&declared);
    household.reached = Reached {
        binds: true,
        ..Reached::default()
    };
    assert!(
        !wrong(&household)
            .iter()
            .any(|said| said.starts_with("service jellyfin.egress")),
        "{:#?}",
        wrong(&household)
    );
}

#[test]
fn a_host_beneath_a_suffix_stands_for_each_name_one_label_beneath_it_alone() {
    for name in ["10-0-0-5.hash.plex.direct", "A.Hash.Plex.Direct"] {
        assert!(stands_for("*.hash.plex.direct", name), "{name}");
    }
    for name in [
        "hash.plex.direct",
        ".hash.plex.direct",
        "a.b.hash.plex.direct",
        "a.hash.plex.direct.evil.org",
        "ahash.plex.direct",
        "a.other.plex.direct",
    ] {
        assert!(!stands_for("*.hash.plex.direct", name), "{name}");
    }
    assert!(stands_for("plex.tv", "Plex.TV"));
    assert!(!stands_for("plex.tv", "a.plex.tv"));
}
