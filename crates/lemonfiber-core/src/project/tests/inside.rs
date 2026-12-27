use lemonfiber_manifest::container::inside::Internal;
use lemonfiber_manifest::container::{Network, Publish};
use serde_norway::Value as Yaml;

use super::{carried, entry, inside_the_guard, ports, project, sequence, text};
use crate::test_support::{a_placed, an_installed};

#[test]
fn a_service_inside_the_egress_guard_activates_the_guards_profile_and_no_other() {
    let mut inside = a_placed("client", &[], None);
    inside.fields.network = Some(inside_the_guard());
    let manifest = carried();
    let installed = [an_installed("client", vec![inside])];
    let topology = project(&manifest, &installed).topology;
    let guard: std::collections::BTreeSet<String> = manifest
        .services
        .iter()
        .filter(|service| service.id == "gluetun")
        .map(|service| service.profile.clone())
        .collect();

    let hosting = |service: &str| {
        super::super::hosting(&manifest, &installed, &topology, &[service.to_owned()])
    };

    assert!(!guard.is_empty());
    assert_eq!(hosting("client"), guard);
    assert!(hosting("gluetun").is_empty());
}

#[test]
fn a_service_inside_a_plugins_egress_guard_activates_that_plugins_profile() {
    let mut inside = a_placed("client", &[], None);
    inside.fields.network = Some(inside_the_guard());
    let mut manifest = carried();
    manifest.services.retain(|service| {
        !service
            .provides
            .iter()
            .any(|one| one == "network.egress-guard")
    });
    let installed = [
        an_installed(
            "tunnel",
            vec![a_placed("tunnel", &["network.egress-guard"], None)],
        ),
        an_installed("client", vec![inside]),
    ];
    let topology = project(&manifest, &installed).topology;

    let hosting = super::super::hosting(&manifest, &installed, &topology, &["client".to_owned()]);

    assert_eq!(
        hosting,
        std::iter::once(crate::plugin::profile("tunnel")).collect()
    );
}

#[test]
fn a_service_inside_the_egress_guard_has_no_network_and_its_ports_are_the_guards() {
    let mut inside = a_placed("client", &[], Some(18999));
    inside.fields.network = Some(inside_the_guard());
    inside.fields.publish = vec![Publish {
        port: 18998,
        listens: None,
    }];
    let project = project(&carried(), &[an_installed("client", vec![inside])]);
    let client = entry(&project, "client");
    assert_eq!(text(&client, "network_mode"), "service:gluetun");
    assert!(ports(&client).is_empty());
    let guard = ports(&entry(&project, "gluetun"));
    for port in ["18999", "18998"] {
        assert!(guard.iter().any(|written| written.contains(port)), "{port}");
    }
    let networks = entry(&project, "gluetun")
        .get("networks")
        .and_then(Yaml::as_mapping)
        .cloned()
        .unwrap_or_default();
    assert!(!networks.is_empty());
    for (name, held) in &networks {
        let aliases = sequence(held, "aliases");
        assert!(
            aliases.iter().any(|alias| alias == "client")
                && !aliases.iter().any(|alias| alias == "gluetun"),
            "{name:?}: {aliases:?}"
        );
    }
}

/// Where two guards fill the capability a service runs inside and nothing chooses
/// between them, it runs inside neither.
#[test]
fn a_service_inside_a_guard_two_fill_and_none_is_chosen_runs_inside_neither() {
    let mut inside = a_placed("client", &[], None);
    inside.fields.network = Some(inside_the_guard());
    let rival = a_placed(
        "rival-guard",
        &[lemonfiber_manifest::container::EGRESS_GUARD],
        None,
    );
    let project = project(
        &carried(),
        &[
            an_installed("client", vec![inside]),
            an_installed("rival", vec![rival]),
        ],
    );

    assert!(!matches!(
        project.topology.placed.get("client"),
        Some(crate::topology::Placed::Inside(_))
    ));
}

#[test]
fn the_profiles_closed_over_take_in_the_host_of_every_service_under_them() {
    let mut inside = a_placed("client", &[], None);
    inside.fields.network = Some(inside_the_guard());
    let manifest = carried();
    let installed = [an_installed("client", vec![inside])];
    let topology = project(&manifest, &installed).topology;
    let client: std::collections::BTreeSet<String> =
        installed.iter().map(crate::plugin::profile_of).collect();
    let guard = super::super::hosting(&manifest, &installed, &topology, &["client".to_owned()]);

    let closed = super::super::closed(&manifest, &installed, &topology, client.clone());

    assert!(!guard.is_empty());
    assert!(client.union(&guard).all(|profile| closed.contains(profile)));
}

#[test]
fn a_service_inside_a_network_an_adapter_fills_is_written_inside_the_upstream_it_fronts() {
    let guard = lemonfiber_manifest::container::EGRESS_GUARD;
    let mut manifest = carried();
    manifest
        .services
        .retain(|service| !service.provides.iter().any(|named| named == guard));
    let tunnel = a_placed("tunnel", &[], None);
    let mut adapter = a_placed("tunnel-adapter", &[guard], None);
    adapter.fronts = Some("tunnel".to_owned());
    let mut downloader = a_placed("downloader", &[], None);
    downloader.fields.network = Some(Network {
        via: Some(guard.to_owned()),
        fenced: false,
        internal: Internal::Declared(false),
        egress_for: None,
        fronted: false,
    });
    let project = project(
        &manifest,
        &[
            an_installed("vpn", vec![tunnel, adapter]),
            an_installed("dl", vec![downloader]),
        ],
    );
    assert_eq!(
        text(&entry(&project, "downloader"), "network_mode"),
        "service:tunnel"
    );
}
