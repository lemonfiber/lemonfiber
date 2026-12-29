//! A service whose image leads something mounted in it over the program that holds it back
//! until the network it runs in is closed.

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr};

use lemonfiber_manifest::container::Network;

use super::super::{generated, guarded, Project, Reading, UNFENCED};
use super::{carried, entry, inside_the_guard, sequence, text};
use crate::fence::{Looked, Program, Unfenced, WAITING_IN};
use crate::plugin::{program::pinned, Installed};
use crate::ports::docker::{Led, Lying, Start};
use crate::test_support::fencing::{settled, IMAGE as FENCE};
use crate::test_support::{a_placed, an_installed};
use crate::wiring::Chosen;

const HOST: [IpAddr; 1] = [IpAddr::V4(Ipv4Addr::new(203, 0, 113, 7))];

/// The plugin `client`, its one service on `network`.
fn client(network: Option<Network>) -> Installed {
    let mut client = a_placed("client", &[], Some(18191));
    client.fields.network = network;
    an_installed("theirs", vec![client])
}

/// The network of a service behind a fence of its own.
fn fenced() -> Network {
    Network {
        via: None,
        fenced: true,
        internal: false,
        egress_for: None,
        fronted: false,
    }
}

/// `installed` beside the stack on an engine that closes every network, each image running
/// inside another's answering `lying`, or not having been asked where that is none.
fn written(installed: &[Installed], lying: Option<&Lying>) -> Project {
    let start = Start {
        entrypoint: vec!["/init".to_owned()],
        command: Vec::new(),
    };
    let manifest = carried();
    let chosen = Chosen::read(None);
    let inside = guarded(&manifest, installed, &chosen, false, &|_| None).inside;
    let mut starts: BTreeMap<String, Start> = inside
        .keys()
        .map(|image| (image.clone(), start.clone()))
        .collect();
    let mut looked: BTreeMap<String, Looked> = inside
        .into_iter()
        .filter_map(|(image, paths)| Some((image, Looked::at(paths, lying?.clone()))))
        .collect();
    for image in installed.iter().flat_map(|one| &one.services).map(pinned) {
        starts.entry(image.clone()).or_insert_with(|| start.clone());
        if let Some(lying) = lying {
            looked
                .entry(image)
                .or_insert_with(|| Looked::at(std::collections::BTreeSet::new(), lying.clone()));
        }
    }
    settled(|networks| {
        generated(
            &manifest,
            installed,
            &chosen,
            &Reading {
                fence: Some(FENCE),
                host: &HOST,
                networks,
                nftables: true,
                starts: Some(&starts),
                lying: &looked,
                program: Program::Held,
                ..Reading::bare()
            },
        )
    })
}

/// An image leading `path` to `to`.
fn leading(path: &str, to: &str) -> Lying {
    Lying {
        volumes: Vec::new(),
        led: vec![Led {
            path: path.to_owned(),
            to: to.to_owned(),
        }],
    }
}

/// Where the configuration of the client is mounted in it.
fn configured(installed: &Installed) -> String {
    let image = installed.services.first().map(pinned).unwrap_or_default();
    guarded(
        &carried(),
        std::slice::from_ref(installed),
        &Chosen::read(None),
        false,
        &|_| None,
    )
    .inside
    .remove(&image)
    .and_then(|paths| paths.into_iter().next())
    .unwrap_or_default()
}

/// Why `project` holds the client back.
fn why(project: &Project) -> Option<Unfenced> {
    project
        .unfenced
        .iter()
        .find(|(service, _)| service == "client")
        .map(|(_, why)| why.clone())
}

/// Hold `client` to being refused where its image leads a mount over the waiting program, and
/// to being started where that link leads elsewhere.
fn refused_only_over_the_program(client: &Installed) {
    let installed = std::slice::from_ref(client);
    let path = configured(client);
    assert!(path.starts_with('/'), "{path}");

    let project = written(installed, Some(&leading(&path, WAITING_IN)));
    let said = why(&project)
        .map(|why| why.why("client"))
        .unwrap_or_default();
    assert!(said.contains(&path), "{said}");
    assert!(said.contains("lemonfiber plugin remove theirs"), "{said}");
    let held = entry(&project, "client");
    assert!(sequence(&held, "profiles").contains(&UNFENCED.to_owned()));
    assert_eq!(text(&held, "network_mode"), "none");

    assert_eq!(
        why(&written(installed, Some(&leading(&path, "/srv/config")))),
        None
    );
}

#[test]
fn a_service_inside_a_guard_whose_image_leads_a_mount_over_the_program_is_refused() {
    refused_only_over_the_program(&client(Some(inside_the_guard())));
}

#[test]
fn a_service_behind_a_fence_whose_image_leads_a_mount_over_the_program_is_refused() {
    refused_only_over_the_program(&client(Some(fenced())));
}

#[test]
fn a_service_in_no_other_services_network_is_not_refused_for_a_link() {
    let client = client(None);
    let project = written(
        std::slice::from_ref(&client),
        Some(&leading(WAITING_IN, "/config")),
    );

    assert_eq!(why(&project), None);
    let entry = entry(&project, "client");
    assert!(!sequence(&entry, "profiles").contains(&UNFENCED.to_owned()));
}

#[test]
fn an_image_the_engine_was_not_asked_about_is_not_taken_to_hold_no_link() {
    let client = client(Some(inside_the_guard()));
    let project = written(std::slice::from_ref(&client), None);

    let found = why(&project);
    assert_eq!(found, Some(Unfenced::Unlooked));
    assert!(found.is_some_and(
        |why| why.unanswered() && why.why("client").contains("client runs inside another")
    ));
}

#[test]
fn every_part_the_bundle_carries_starts_where_its_image_leads_nothing_elsewhere() {
    let parts = crate::test_support::adapted::installed_parts();
    let inside = guarded(&carried(), &parts, &Chosen::read(None), false, &|_| None).inside;
    assert!(!inside.is_empty());

    let project = written(&parts, Some(&Lying::default()));

    let refused: Vec<_> = project
        .unfenced
        .iter()
        .filter(|(_, why)| matches!(why, Unfenced::Covered(_) | Unfenced::Unlooked))
        .collect();
    assert!(refused.is_empty(), "{refused:?}");
}

#[test]
fn no_manifest_the_bundle_carries_mounts_one_folder_beneath_another_it_writes_to() {
    let mut read = 0;
    for pinned in lemonfiber_bundled::PINNED {
        let Ok(manifest) = lemonfiber_plugin::Manifest::from_toml(pinned.copy) else {
            unreachable!("{} reads", pinned.first_party.plugin);
        };
        for service in &manifest.services {
            let broken = service
                .container(&manifest.plugin.id, &manifest.secrets)
                .broken();
            assert!(
                broken.iter().all(|(_, what)| !what.contains("lies inside")),
                "{}: {broken:?}",
                service.id
            );
            read += 1;
        }
    }
    assert!(read > 0);
}
