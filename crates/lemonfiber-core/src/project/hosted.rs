//! The profiles Compose has to have active for the services under them to hold together.

use std::collections::BTreeSet;

use lemonfiber_manifest::Manifest;

use crate::plugin::Installed;
use crate::topology::Topology;

/// `profiles` with the profile of each service a service under one of them runs inside,
/// until none is missing: Compose refuses a project in which an active service runs inside
/// one whose profile is not active, whatever service the command names.
#[must_use]
pub fn closed(
    manifest: &Manifest,
    installed: &[Installed],
    topology: &Topology,
    mut profiles: BTreeSet<String>,
) -> BTreeSet<String> {
    let services: Vec<String> = manifest
        .services
        .iter()
        .map(|service| service.id.clone())
        .chain(
            installed
                .iter()
                .flat_map(|one| one.services.iter().map(|placed| placed.service.clone())),
        )
        .collect();
    loop {
        let under: Vec<String> = services
            .iter()
            .filter(|service| {
                super::profile_of(manifest, installed, service)
                    .is_some_and(|profile| profiles.contains(&profile))
            })
            .cloned()
            .collect();
        let hosts = super::hosting(manifest, installed, topology, &under);
        if hosts.is_subset(&profiles) {
            return profiles;
        }
        profiles.extend(hosts);
    }
}
