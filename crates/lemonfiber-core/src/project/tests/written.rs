use std::collections::BTreeSet;

use serde_norway::Value as Yaml;

use super::super::{Project, Reading, generated};
use super::{carried, entry, environment, project};
use crate::plugin::Installed;
use crate::wiring::Chosen;

/// `part` as an install of another copy than the one this build pins recorded it.
fn from_another_copy(part: &Installed) -> Installed {
    Installed {
        manifest: format!("{}-elsewhere", part.manifest),
        tree: format!("{}-elsewhere", part.tree),
        ..part.clone()
    }
}

/// Each part of the bundle keeps the place of the stack's service whichever copy it was
/// installed from: every service stands in the project once, in the profile the bundle
/// names, written as it is from the pinned copy.
#[test]
fn a_part_installed_from_another_copy_is_written_as_from_the_one_pinned() {
    let manifest = carried();
    let parts = crate::test_support::adapted::installed_parts();
    let behind: Vec<Installed> = parts.iter().map(from_another_copy).collect();
    assert!(!parts.is_empty());

    for (part, other) in parts.iter().zip(&behind) {
        let written = project(&manifest, std::slice::from_ref(other));
        assert_eq!(
            crate::project::document::unreadable(&written.text),
            None,
            "{}",
            part.plugin
        );
        assert_eq!(
            written.text,
            project(&manifest, std::slice::from_ref(part)).text,
            "{}",
            part.plugin
        );
        assert_eq!(
            crate::plugin::profile_of(other),
            crate::plugin::profile_of(part)
        );
        assert_ne!(
            crate::plugin::profile_of(other),
            crate::plugin::profile(&part.plugin)
        );
    }
    let together = project(&manifest, &behind);
    assert_eq!(crate::project::document::unreadable(&together.text), None);
    assert_eq!(together.text, project(&manifest, &parts).text);
}

/// A service another plugin holds the id of is written once, as the plugin's: the project
/// holds one service under an id.
#[test]
fn a_stack_service_whose_id_a_plugin_holds_is_not_written_beside_it() {
    let stranger = crate::test_support::an_installed(
        "comics",
        vec![crate::test_support::a_placed("jellyfin", &[], Some(25600))],
    );
    let written = project(&carried(), &[stranger]);

    assert_eq!(crate::project::document::unreadable(&written.text), None);
    assert_eq!(
        entry(&written, "jellyfin")
            .get("profiles")
            .and_then(|profiles| profiles.get(0))
            .and_then(Yaml::as_str),
        Some(crate::plugin::profile("comics").as_str())
    );
}

#[test]
fn a_document_holding_a_service_twice_is_unreadable_and_names_it() {
    let twice = "services:\n  seerr:\n    image: a\n  seerr:\n    image: b\n";
    let said = crate::project::document::unreadable(twice).unwrap_or_default();
    assert!(said.contains("seerr"), "{said}");
}

#[test]
fn a_stack_setting_holding_a_dollar_is_written_so_compose_substitutes_nothing() {
    let setting = |name: &str| (name == "flaresolverr:log-level").then(|| "a$b${HOME}".to_owned());
    let reading = Reading {
        setting: &setting,
        ..Reading::bare()
    };
    let project = generated(&carried(), &[], &Chosen::read(None), &reading);
    assert_eq!(
        environment(&entry(&project, "flaresolverr"), "LOG_LEVEL"),
        "a$$b$${HOME}"
    );
}

#[test]
fn only_a_declared_memory_ceiling_is_written_as_a_limit_and_an_estimate_never_is() {
    let manifest = carried();
    let project = project(&manifest, &[]);
    let written: Vec<_> = manifest
        .services
        .iter()
        .map(|service| (service, entry(&project, &service.id)))
        .filter(|(_, written)| !written.is_null())
        .collect();
    assert!(
        written.iter().any(|(service, _)| {
            service.memory_mib.is_some() && service.mem_limit_mib.is_none()
        })
    );
    assert!(
        written
            .iter()
            .any(|(service, _)| service.mem_limit_mib.is_some())
    );
    for (service, written) in written {
        assert_eq!(
            written
                .get("mem_limit")
                .and_then(Yaml::as_str)
                .map(str::to_owned),
            service.mem_limit_mib.map(|mib| format!("{mib}m")),
            "{}",
            service.id
        );
    }
}

#[test]
fn a_stack_service_s_declared_hostname_is_its_container_s_and_no_other_is_written() {
    let mut manifest = carried();
    let unnamed = project(&manifest, &[]);
    let written =
        |project: &Project, id: &str| Some(entry(project, id)).filter(|written| !written.is_null());
    let named = manifest
        .services
        .iter_mut()
        .find(|service| written(&unnamed, &service.id).is_some())
        .map(|service| {
            service.container_hostname = Some("named".to_owned());
            service.id.clone()
        });
    assert!(named.is_some());
    let project = project(&manifest, &[]);

    for service in &manifest.services {
        let hostname = written(&project, &service.id).and_then(|written| {
            written
                .get("hostname")
                .and_then(Yaml::as_str)
                .map(str::to_owned)
        });
        assert_eq!(hostname, service.container_hostname, "{}", service.id);
    }
    assert!(
        manifest
            .services
            .iter()
            .any(|service| service.container_hostname.is_none()
                && written(&project, &service.id).is_some()),
        "a service that declares no hostname is written"
    );
}

/// Every port of the services named is on this machine's own interface alone, once each,
/// and every other service is published as it was.
#[test]
fn a_closed_project_is_reached_from_this_machine_alone() {
    let text = "services:\n  server:\n    ports:\n      - 0.0.0.0:8096:8096\n  narrowed:\n    \
                ports:\n      - 192.0.2.4:80:81\n      - 127.0.0.1:80:81\n      - 127.0.0.1::9\n  \
                other:\n    ports:\n      - 0.0.0.0:7:7\n  silent:\n    networks:\n";

    let (closed, _) = closed(text, &["server", "narrowed", "silent"]).unwrap_or_default();

    let ports: Vec<&str> = closed
        .lines()
        .filter_map(|line| line.trim().strip_prefix("- "))
        .map(|port| port.trim_matches('\''))
        .collect();
    assert_eq!(
        ports,
        vec![
            "127.0.0.1:80:81",
            "127.0.0.1::9",
            "0.0.0.0:7:7",
            "127.0.0.1:8096:8096"
        ],
        "{closed}"
    );
}

/// `text` with each of `names` closed, and the networks they alone join.
fn closed(text: &str, names: &[&str]) -> Result<(String, BTreeSet<String>), String> {
    let names: Vec<String> = names.iter().map(|one| (*one).to_owned()).collect();
    crate::project::document::closed(text, &names)
}

/// Each closed service is left on the networks none but closed ones join, and on none at all
/// where it joins no such network.
#[test]
fn a_closed_project_leaves_no_service_on_a_network_another_joins() {
    let text = r"
services:
  server:
    networks:
      own: {}
      front: {}
      asked:
        ipv4_address: 10.80.96.19
  adapter:
    networks: [front, asked]
  beside:
    networks: [asked]
  asker:
    networks: [asked]
  inside:
    network_mode: service:server
";

    let (closed, own) =
        closed(text, &["server", "adapter", "beside", "inside"]).unwrap_or_default();

    assert_eq!(own.into_iter().collect::<Vec<_>>(), ["front", "own"]);
    let read: serde_json::Value = serde_norway::from_str(&closed).unwrap_or_default();
    let of = |at: &str| read.pointer(&format!("/services/{at}")).cloned();
    assert_eq!(
        of("server/networks"),
        Some(serde_json::json!({ "front": {}, "own": {} }))
    );
    assert_eq!(of("adapter/networks"), Some(serde_json::json!(["front"])));
    assert_eq!(of("beside/networks"), None);
    assert_eq!(of("beside/network_mode"), Some("none".into()));
    assert_eq!(of("asker/networks"), Some(serde_json::json!(["asked"])));
    assert_eq!(of("inside/network_mode"), Some("service:server".into()));
}

#[test]
fn a_service_inside_the_network_of_one_left_open_cannot_be_closed() {
    let text = "services:\n  server:\n    network_mode: service:vpn\n  vpn: {}\n";
    assert_eq!(
        closed(text, &["server"]).err().as_deref(),
        Some("server runs inside the network of vpn")
    );
    assert!(closed(text, &["server", "vpn"]).is_ok());
}
