use std::net::{IpAddr, Ipv4Addr};

use lemonfiber_manifest::Manifest;
use serde_norway::Value as Yaml;

use super::super::{generated, stopping, Project, Reading, UNLINED};
use super::egressed::EGRESS;
use super::{carried, entry, environment, ports, sequence, text};
use crate::line::{
    Line, ADDRESS, CERTIFICATE, CERTIFICATE_SHA256, GUARD, PORT, THIS_MACHINE, TLS_PORT,
};
use crate::plugin::Installed;
use crate::test_support::{
    a_contracted_gate, a_contracted_media_server, MEDIA_ADAPTER, MEDIA_UPSTREAM,
};
use crate::wiring::Chosen;
use lemonfiber_manifest::container::{Constant, Value};

const SHA256: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

/// A line to a server on this machine.
fn here() -> Line {
    Line {
        address: "http://host.docker.internal:8096/films".to_owned(),
        certificate_sha256: None,
        this_machine: vec![
            IpAddr::V4(Ipv4Addr::new(172, 17, 0, 1)),
            IpAddr::V4(Ipv4Addr::new(192, 168, 1, 20)),
        ],
        port: 8096,
        tls_port: 8920,
    }
}

/// A line to a server on another machine, whose certificate the operator agreed to.
fn elsewhere() -> Line {
    Line {
        address: "https://192.168.1.30:8920".to_owned(),
        certificate_sha256: Some(SHA256.to_owned()),
        this_machine: Vec::new(),
        ..here()
    }
}

/// The stack with a plugin's media server beside it, written with `line` in that server's
/// place where one stands there, and `egress` as the pinned image.
fn written(line: Option<&Line>, egress: Option<&str>) -> Project {
    let manifest: Manifest = carried();
    let installed: Vec<Installed> = vec![a_contracted_media_server(None)];
    generated(
        &manifest,
        &installed,
        &Chosen::read(None),
        &Reading {
            egress,
            line: line.map(|line| (MEDIA_UPSTREAM, line)),
            ..Reading::bare()
        },
    )
}

fn holds(entry: &Yaml, key: &str) -> bool {
    entry.get(key).is_some_and(|value| !value.is_null())
}

#[test]
fn the_line_stands_under_the_servers_id_and_nothing_of_the_server_is_written() {
    let project = written(Some(&here()), Some(EGRESS));
    let line = entry(&project, MEDIA_UPSTREAM);

    assert_eq!(text(&line, "image"), EGRESS);
    assert_eq!(sequence(&line, "command"), ["line"]);
    assert_eq!(line.get("read_only").and_then(Yaml::as_bool), Some(true));
    assert_eq!(text(&line, "mem_limit"), "160m");
    let kernel = line.get("sysctls");
    for (setting, value) in [
        ("net.ipv4.tcp_rmem", "4096 131072 2097152"),
        ("net.ipv4.tcp_wmem", "4096 16384 2097152"),
    ] {
        let set = kernel.and_then(|kernel| kernel.get(setting));
        assert_eq!(set.and_then(Yaml::as_str), Some(value), "{setting}");
    }
    let of_the_server = entry(&written(None, Some(EGRESS)), MEDIA_UPSTREAM);
    assert!(!holds(&of_the_server, "sysctls"));
    assert!(ports(&line).is_empty(), "it publishes nothing");
    for absent in ["cap_add", "devices", "group_add", "env_file"] {
        assert!(!holds(&line, absent), "{absent}: {line:?}");
    }
    let checked = line.get("healthcheck").map(|check| sequence(check, "test"));
    assert_eq!(
        checked,
        Some(
            ["CMD", "/egress", "line", "health"]
                .map(str::to_owned)
                .to_vec()
        )
    );
    let volumes = sequence(&line, "volumes");
    assert!(
        matches!(volumes.as_slice(), [one] if one.ends_with(":/config:ro")),
        "{volumes:?}"
    );
}

#[test]
fn a_line_to_this_machine_is_handed_where_it_may_go() {
    let project = written(Some(&here()), Some(EGRESS));
    let line = entry(&project, MEDIA_UPSTREAM);

    for (name, value) in [
        (ADDRESS, "http://host.docker.internal:8096/films"),
        (THIS_MACHINE, "172.17.0.1,192.168.1.20"),
        (PORT, "8096"),
        (TLS_PORT, "8920"),
        (CERTIFICATE, "/config/lemonfiber/internal.p12"),
        (CERTIFICATE_SHA256, ""),
        (GUARD, "10.80.96.18"),
    ] {
        assert_eq!(environment(&line, name), value, "{name}");
    }
    assert_eq!(
        sequence(&line, "extra_hosts"),
        ["host.docker.internal:host-gateway"]
    );
}

#[test]
fn a_line_is_told_who_the_guard_is_where_one_stands_before_it() {
    let guard = std::net::Ipv4Addr::new(10, 80, 96, 18);
    let told = |guard| {
        here()
            .handed("/config/internal.p12".to_owned(), guard)
            .remove(GUARD)
    };

    assert_eq!(told(None), None);
    assert_eq!(
        told(Some(guard)),
        Some(Value::Constant(Constant::Text("10.80.96.18".to_owned())))
    );
}

#[test]
fn a_line_to_another_machine_holds_its_certificate_and_no_address_of_this_one() {
    let project = written(Some(&elsewhere()), Some(EGRESS));
    let line = entry(&project, MEDIA_UPSTREAM);

    assert_eq!(environment(&line, CERTIFICATE_SHA256), SHA256);
    assert_eq!(environment(&line, THIS_MACHINE), "");
    assert!(sequence(&line, "extra_hosts").is_empty());
}

#[test]
fn a_server_no_line_can_stand_in_for_is_held_back_and_never_run() {
    let project = written(Some(&here()), None);
    let held = entry(&project, MEDIA_UPSTREAM);

    let of_the_server = entry(&written(None, None), MEDIA_UPSTREAM);
    let own = sequence(&of_the_server, "profiles");
    let stopped = own.iter().map(|profile| stopping(profile));
    let expected: Vec<String> = std::iter::once(UNLINED.to_owned()).chain(stopped).collect();
    assert_eq!(sequence(&held, "profiles"), expected);
    assert_eq!(text(&held, "image"), "");
}

#[test]
fn everything_beside_the_line_is_written_and_placed_as_beside_the_server() {
    let beside_the_line = written(Some(&here()), Some(EGRESS));
    let beside_the_server = written(None, Some(EGRESS));

    assert_eq!(
        entry(&beside_the_line, MEDIA_ADAPTER),
        entry(&beside_the_server, MEDIA_ADAPTER)
    );
    assert_eq!(beside_the_line.topology, beside_the_server.topology);
    assert_ne!(
        entry(&beside_the_line, MEDIA_UPSTREAM),
        entry(&beside_the_server, MEDIA_UPSTREAM)
    );
}

/// [`written`], beside a request gate that asks for the media server, and nothing but its own
/// adapter reaching what stands in that one's place where `apart`.
fn beside_a_gate(line: Option<&Line>, apart: bool) -> Project {
    let manifest: Manifest = carried();
    let mut gate = a_contracted_gate();
    for placed in &mut gate.services {
        for asking in &mut placed.asks {
            asking.native = None;
        }
    }
    let chosen = format!("identity.source={MEDIA_ADAPTER},media.serve={MEDIA_ADAPTER}");
    generated(
        &manifest,
        &[a_contracted_media_server(None), gate],
        &Chosen::read(Some(&chosen)),
        &Reading {
            egress: Some(EGRESS),
            line: line.map(|line| (MEDIA_UPSTREAM, line)),
            apart: apart.then_some(MEDIA_UPSTREAM),
            ..Reading::bare()
        },
    )
}

/// Whichever server stands there, no service of the project is on a network with it or with its
/// adapter, whatever either is asked for by, and the two reach each other.
#[test]
fn nothing_in_the_project_reaches_a_server_that_is_apart() {
    for line in [Some(here()), None] {
        let project = beside_a_gate(line.as_ref(), true);

        for (one, other) in [
            (MEDIA_UPSTREAM, MEDIA_ADAPTER),
            (MEDIA_ADAPTER, MEDIA_UPSTREAM),
        ] {
            let beside = project.topology.beside(one);
            let beside: Vec<&str> = beside.iter().map(String::as_str).collect();
            assert_eq!(beside, [other], "{one}");
        }
        if line.is_some() {
            let line = entry(&project, MEDIA_UPSTREAM);
            assert!(!holds(&line, "ports"));
            assert_eq!(environment(&line, GUARD), "", "it is handed no guard");
        }
    }
    let open = beside_a_gate(Some(&here()), false).topology;
    let near: Vec<_> = [MEDIA_UPSTREAM, MEDIA_ADAPTER]
        .map(|one| open.beside(one))
        .into();
    let gate = crate::app::gating::SERVICE;
    assert!(near.iter().any(|near| near.contains(gate)), "{near:?}");
}

/// A service that owes being set up is held back from every start.
#[test]
fn a_service_that_owes_being_set_up_is_held_back() {
    let manifest: Manifest = carried();
    let project = generated(
        &manifest,
        &[a_contracted_media_server(None)],
        &Chosen::read(None),
        &Reading {
            unset: Some(MEDIA_UPSTREAM),
            ..Reading::bare()
        },
    );
    assert!(project.owing.contains(&MEDIA_UPSTREAM.to_owned()));
}
