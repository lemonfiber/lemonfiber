//! Where a service answers the others of the project.

use lemonfiber_manifest::Manifest;

use super::Installed;

/// The port the named service answers on inside the project's networks.
pub(super) fn listening(manifest: &Manifest, installed: &[Installed], id: &str) -> Option<u16> {
    let bundled = manifest
        .services
        .iter()
        .find(|service| service.id == id)
        .map(|service| service.listens.or(service.port));
    let brought = || {
        installed
            .iter()
            .flat_map(|one| &one.services)
            .find(|placed| placed.service == id)
            .map(|placed| placed.listens.or_else(|| placed.published()))
    };
    bundled.or_else(brought).flatten()
}
