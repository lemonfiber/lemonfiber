use serde_norway::Value as Yaml;

use super::super::{generated, Project, Reading};
use super::egressed::{EGRESS, MACHINE};
use super::{carried, entry, ports, project, sequence};
use crate::wiring::Chosen;

/// The project the carried stack and every part it installs come to on a machine whose
/// engine answered its addresses, with the bundle's egress pinned, as a start writes it.
fn installed_here() -> Project {
    generated(
        &carried(),
        &crate::test_support::adapted::installed_parts(),
        &Chosen::read(None),
        &Reading {
            egress: Some(EGRESS),
            host: &MACHINE,
            ..Reading::bare()
        },
    )
}

fn beside(project: &Project, id: &str) -> Vec<String> {
    let document: Yaml = serde_norway::from_str(&project.text).unwrap_or_default();
    let services = document
        .get("services")
        .and_then(Yaml::as_mapping)
        .cloned()
        .unwrap_or_default();
    let theirs = sequence(&entry(project, id), "networks");
    assert!(!theirs.is_empty(), "{id} is written on networks");
    let mut beside: Vec<String> = services
        .iter()
        .filter_map(|(other, written)| {
            let other = other.as_str()?;
            let shared = sequence(written, "networks")
                .iter()
                .any(|network| theirs.contains(network));
            (other != id && shared).then(|| other.to_owned())
        })
        .collect();
    beside.sort();
    beside
}

fn shared(project: &Project, one: &str, other: &str) -> Vec<String> {
    let theirs = sequence(&entry(project, other), "networks");
    sequence(&entry(project, one), "networks")
        .into_iter()
        .filter(|network| theirs.contains(network))
        .collect()
}

#[test]
fn the_request_gate_is_confined_and_shares_networks_only_with_what_it_and_the_request_service_reach(
) {
    let project = installed_here();
    let gate = entry(&project, "request-gate");
    assert_eq!(gate.get("read_only").and_then(Yaml::as_bool), Some(true));
    assert_eq!(sequence(&gate, "cap_drop"), ["ALL"]);
    assert_eq!(sequence(&gate, "cap_add"), Vec::<String>::new());
    assert_eq!(
        sequence(&gate, "volumes"),
        ["./config/request-gate:/config"]
    );
    assert_eq!(ports(&gate), ["127.0.0.1::5058"]);

    let curators = ["sonarr", "radarr"];
    for curator in curators {
        assert_ne!(entry(&project, curator), Yaml::Null, "{curator} is written");
    }
    assert_eq!(
        beside(&project, "request-gate"),
        [
            "jellyfin",
            "radarr-adapter",
            "request-gate-egress",
            "seerr",
            "sonarr-adapter"
        ]
    );
    let seerr = beside(&project, "seerr");
    assert!(seerr.iter().any(|other| other == "request-gate"));
    for unreached in curators
        .iter()
        .chain(&["sonarr-adapter", "radarr-adapter", "jellyfin"])
    {
        assert!(
            !seerr.iter().any(|other| other == unreached),
            "the request service shares a network with {unreached}: {seerr:?}"
        );
    }
    assert_eq!(
        shared(&project, "seerr", "jellyfin-adapter"),
        ["ask__seerr__identity.source__jellyfin-adapter"]
    );
    for published in curators.iter().chain(&[
        "sonarr-adapter",
        "radarr-adapter",
        "jellyfin",
        "jellyfin-adapter",
    ]) {
        let on = ports(&entry(&project, published));
        assert!(
            on.iter().all(|port| port.starts_with("127.0.0.1:")),
            "{published} publishes beyond loopback, where the request service's route off the host reaches it: {on:?}"
        );
    }
}

#[test]
fn the_host_gateway_is_written_only_for_a_service_that_tells_the_core_what_happened() {
    let installed = crate::test_support::adapted::installed_parts();
    let project = project(&carried(), &installed);
    let mut telling: Vec<String> = installed
        .iter()
        .flat_map(|part| &part.services)
        .filter(|placed| crate::notify::events::tells(&placed.speaks))
        .map(|placed| placed.service.clone())
        .collect();
    telling.sort();
    let document: Yaml = serde_norway::from_str(&project.text).unwrap_or_default();
    let mut reaching: Vec<String> = document
        .get("services")
        .and_then(Yaml::as_mapping)
        .into_iter()
        .flatten()
        .filter(|(_, written)| !sequence(written, "extra_hosts").is_empty())
        .filter_map(|(id, _)| id.as_str().map(str::to_owned))
        .collect();
    reaching.sort();

    for (speaker, told) in [
        ("sonarr-adapter", true),
        ("jellyfin-adapter", true),
        ("request-gate", false),
        ("seerr-adapter", false),
    ] {
        assert_eq!(reaching.iter().any(|id| id == speaker), told, "{speaker}");
    }
    assert_eq!(reaching, telling);
    assert_eq!(
        sequence(&entry(&project, "sonarr-adapter"), "extra_hosts"),
        [format!("{}:host-gateway", crate::notify::events::HOST)]
    );
}
