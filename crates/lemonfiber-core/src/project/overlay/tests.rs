//! Reading the services and host ports a stack's Compose files declare.

use std::collections::BTreeSet;
use std::path::PathBuf;

use super::{closed, read};

/// What `text` declares, with `LAN_PORT` set to 9000 and nothing else set.
fn declared(text: &str) -> (Vec<String>, Vec<(u16, String)>) {
    let (services, ports) = read(
        &[(PathBuf::from("compose.yml"), text.to_owned())],
        &|name| (name == "LAN_PORT").then(|| "9000".to_owned()),
    );
    (
        services.into_iter().map(|one| one.service).collect(),
        ports
            .into_iter()
            .map(|one| (one.port, one.service))
            .collect(),
    )
}

#[test]
fn every_service_is_read_by_name() {
    let (services, _) = declared("services:\n  a: {}\n  b:\n    image: x\n");
    assert_eq!(services, ["a", "b"]);
}

/// The host side is read in every form a mapping is written in, and only the host side.
#[test]
fn the_host_side_of_every_mapping_is_read() {
    let (_, ports) = declared(concat!(
        "services:\n",
        "  a:\n",
        "    ports:\n",
        "      - \"${LAN_BIND:-0.0.0.0}:80:8080\"\n",
        "      - \"127.0.0.1:9696:9696\"\n",
        "      - \"5055:5055\"\n",
        "      - \"[::1]:7000:7000\"\n",
        "      - \"${LAN_PORT:-1}:1\"\n",
        "      - \"${UNSET:-8443}:443\"\n",
        "      - \"6000-6002:6000-6002\"\n",
        "      - published: 4533\n",
        "        target: 4533\n",
        "      - published: \"3000\"\n",
        "        target: 3000\n",
    ));
    let found: Vec<u16> = ports.into_iter().map(|(port, _)| port).collect();
    assert_eq!(
        found,
        [
            80, 9696, 5055, 7000, 9000, 8443, 6000, 6001, 6002, 4533, 3000
        ]
    );
}

/// What publishes no host port of its own over TCP publishes nothing a plugin can meet.
#[test]
fn a_container_port_alone_udp_and_an_unresolved_port_are_nothing() {
    let (_, ports) = declared(concat!(
        "services:\n",
        "  a:\n",
        "    ports:\n",
        "      - \"8080\"\n",
        "      - 9090\n",
        "      - \"51820:51820/udp\"\n",
        "      - published: 53\n",
        "        protocol: udp\n",
        "      - \"${UNSET}:1\"\n",
        "      - \"7000-6000:1\"\n",
        "      - target: 1\n",
    ));
    assert!(ports.is_empty(), "{ports:?}");
}

/// A file that is not a Compose file declares nothing.
#[test]
fn a_file_that_is_not_compose_declares_nothing() {
    assert_eq!(declared("not: [valid"), (Vec::new(), Vec::new()));
    assert_eq!(declared("name: x\n"), (Vec::new(), Vec::new()));
}

/// Anchors are applied before reading, as Compose applies them.
#[test]
fn anchors_are_applied_first() {
    let (_, ports) = declared(concat!(
        "x-published: &published\n",
        "  ports: [\"8096:8096\"]\n",
        "services:\n",
        "  a:\n",
        "    <<: *published\n",
    ));
    assert_eq!(ports, [(8096, "a".to_owned())]);
}

/// A merge key that holds no mapping is a file Compose would refuse, so it declares
/// nothing rather than what reading around it would make of it.
#[test]
fn a_merge_that_cannot_be_applied_declares_nothing() {
    assert_eq!(
        declared("services:\n  a:\n    <<: 5\n    ports: [\"80:80\"]\n"),
        (Vec::new(), Vec::new())
    );
}

/// A service named by something other than a string is no name a service is known by.
#[test]
fn a_service_not_named_by_a_string_is_not_read() {
    let (services, _) = declared("services:\n  1: {}\n  b: {}\n");
    assert_eq!(services, ["b"]);
}

#[test]
fn every_service_a_file_declares_is_named_in_order_and_nothing_else() {
    assert_eq!(
        super::named(
            "services:\n  sonarr:\n    ports: [\"1:2\"]\n  radarr: {}\nvolumes:\n  x: {}\n"
        ),
        ["sonarr", "radarr"]
    );
    assert!(super::named("volumes:\n  x: {}\n").is_empty());
    assert!(super::named("{ not yaml").is_empty());
}

/// A project whose two services each mount the library once, at `/srv/media`.
const LIBRARY: &str = "services:\n  sonarr:\n    volumes:\n    - /srv/media:/data\n    - ./config/sonarr:/config\n  radarr:\n    volumes:\n    - /srv/media:/data\n";

/// What the operator's environment file names.
fn variable(name: &str) -> Option<String> {
    (name == "DATA_ROOT").then(|| "/srv/media".to_owned())
}

#[test]
fn a_project_alone_crowds_nothing() {
    assert!(super::crowded(LIBRARY, &[], "/data", &variable).is_empty());
}

#[test]
fn an_overlay_mounting_the_library_again_crowds_that_service_alone() {
    let overlay = "services:\n  sonarr:\n    volumes:\n    - ${DATA_ROOT}/downloads:/downloads\n    - type: bind\n      source: /srv/media/films\n      target: /films\n".to_owned();

    let crowded = super::crowded(LIBRARY, &[overlay], "/data", &variable);

    assert_eq!(
        crowded,
        [super::Crowded {
            service: "sonarr".to_owned(),
            mounts: vec![
                "/srv/media:/data".to_owned(),
                "/srv/media/downloads:/downloads".to_owned(),
                "/srv/media/films:/films".to_owned(),
            ],
        }]
    );
}

#[test]
fn an_overlay_replacing_the_library_at_its_target_and_mounting_elsewhere_crowds_nothing() {
    let overlay =
        "services:\n  radarr:\n    volumes:\n    - /mnt/other:/data\n    - /srv/media-old:/old\n"
            .to_owned();

    assert!(super::crowded(LIBRARY, &[overlay], "/data", &variable).is_empty());
}

#[test]
fn a_project_mounting_no_library_crowds_nothing_whatever_the_overlay_mounts() {
    let overlay =
        "services:\n  sonarr:\n    volumes:\n    - /srv/a:/a\n    - /srv/a/b:/b\n".to_owned();

    assert!(super::crowded("services:\n  sonarr: {}\n", &[overlay], "/data", &variable).is_empty());
}

#[test]
fn a_crowded_service_says_how_many_mounts_it_would_see_and_which() {
    let crowded = super::Crowded {
        service: "sonarr".to_owned(),
        mounts: vec![
            "/srv/media:/data".to_owned(),
            "/srv/media/tv:/tv".to_owned(),
        ],
    };

    assert!(crowded.to_string().starts_with(
        "service sonarr mounts 2 paths beneath the data root (/srv/media:/data, /srv/media/tv:/tv);"
    ));
}

/// `text` with what it says of where `server` is reached left out, the network `own` being
/// one it alone joins.
fn server_closed(text: &str) -> Result<serde_json::Value, String> {
    let own = BTreeSet::from(["own".to_owned()]);
    let closed = closed(text, &["server".to_owned()], &own)?;
    Ok(serde_norway::from_str(&closed).unwrap_or_default())
}

/// An overlay publishing the server in either form, on the host's network or on one of the
/// operator's says none of it once closed, and still says everything else.
#[test]
fn an_overlay_no_longer_opens_a_service_once_closed() {
    for opening in [
        "ports: ['8096:8096']",
        "ports: ['${LAN_IP}:8096:8096/tcp']",
        "ports: [{ target: 8096, published: 8096 }]",
        "ports: !override ['8096:8096']",
        "network_mode: host",
        "networks: [lan]",
        "networks: { lan: { ipv4_address: 192.0.2.4 } }",
    ] {
        let text = format!(
            "services:\n  server:\n    {opening}\n    mem_limit: 2g\n  other:\n    \
             ports: ['7:7']\n    networks: [lan]\nnetworks:\n  lan:\n    external: true\n"
        );
        assert_eq!(
            server_closed(&text),
            Ok(serde_json::json!({
                "services": {
                    "server": { "mem_limit": "2g" },
                    "other": { "ports": ["7:7"], "networks": ["lan"] },
                },
                "networks": { "lan": { "external": true } },
            })),
            "{opening}"
        );
    }
}

/// What an anchor merges into the server is taken away with the rest.
#[test]
fn an_overlay_merging_what_opens_a_service_is_closed_too() {
    let text = "x-open: &open\n  ports: ['8096:8096']\nservices:\n  server:\n    <<: *open\n";
    let closed = server_closed(text).unwrap_or_default();
    assert_eq!(
        closed.pointer("/services/server"),
        Some(&serde_json::json!({}))
    );
}

#[test]
fn an_overlay_saying_nothing_of_a_service_is_closed() {
    for text in ["", "services:\n", "services:\n  server:\n", "volumes: {}\n"] {
        assert!(server_closed(text).is_ok(), "{text}");
    }
}

#[test]
fn an_overlay_that_cannot_be_told_to_leave_a_service_closed_says_why() {
    for (text, why) in [
        ("services: [", "it cannot be read"),
        ("include: [other.yml]\n", "it includes another file"),
        (
            "services:\n  server:\n    extends: { file: other.yml, service: server }\n",
            "server extends a service of another file in it",
        ),
        (
            "networks:\n  own:\n    driver: macvlan\n",
            "it changes the network own",
        ),
        (
            "services:\n  tunnel:\n    networks: [own]\n",
            "it joins tunnel to the network own",
        ),
        (
            "services:\n  tunnel:\n    networks: { own: {} }\n",
            "it joins tunnel to the network own",
        ),
    ] {
        let said = server_closed(text).err().unwrap_or_default();
        assert!(said.contains(why), "{said}");
    }
}
