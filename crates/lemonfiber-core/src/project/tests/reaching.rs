use serde_norway::Value as Yaml;

use super::super::Project;
use super::{carried, entry, project, sequence};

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

#[test]
fn the_request_gate_is_confined_and_shares_networks_only_with_what_it_and_the_request_service_reach(
) {
    let project = project(&carried(), &crate::test_support::adapted::installed_parts());
    let gate = entry(&project, "request-gate");
    assert_eq!(gate.get("read_only").and_then(Yaml::as_bool), Some(true));
    assert_eq!(sequence(&gate, "cap_drop"), ["ALL"]);
    assert_eq!(sequence(&gate, "cap_add"), Vec::<String>::new());
    assert_eq!(
        sequence(&gate, "volumes"),
        ["./config/request-gate:/config"]
    );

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
}
