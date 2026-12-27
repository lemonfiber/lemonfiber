//! The sibling an adapter configures as its upstream's rehearsal instance: another service
//! of its plugin, on the upstream's image, speaking no contract, publishing no port and held
//! inside the stack.

use crate::schema::{Manifest, Service};
use crate::Violation;

/// Whether `service`, where it names a rehearsal, names a sibling of `manifest` that runs
/// what its upstream runs and is reached by nothing.
pub(super) fn rehearsed(manifest: &Manifest, service: &Service, found: &mut Vec<Violation>) {
    let Some(rehearsal) = service.rehearsal.as_ref() else {
        return;
    };
    let location = format!("service {}.rehearsal", service.id);
    let named = &rehearsal.service;
    let Some(sibling) = manifest
        .services
        .iter()
        .find(|other| other.id != service.id && other.id == *named)
    else {
        found.push(Violation {
            location,
            message: format!("names {named}, which is no other service of this plugin"),
        });
        return;
    };
    let upstream = service
        .fronts
        .as_deref()
        .and_then(|fronted| manifest.services.iter().find(|one| one.id == fronted));
    let broken = [
        (
            upstream.is_some_and(|upstream| upstream.digest != sibling.digest),
            "is pinned to another image digest than the service it fronts",
        ),
        (!sibling.speaks.is_empty(), "speaks a contract"),
        (
            sibling.port.is_some() || !sibling.publish.is_empty(),
            "publishes a port",
        ),
        (
            !sibling
                .network
                .as_ref()
                .is_some_and(|network| network.internal.always()),
            "does not declare network.internal = true",
        ),
    ];
    found.extend(
        broken
            .into_iter()
            .filter(|(breaks, _)| *breaks)
            .map(|(_, what)| Violation {
                location: location.clone(),
                message: format!(
                    "names {named}, which {what}, and a rehearsal runs the upstream's image \
                     reached by nothing"
                ),
            }),
    );
}

#[cfg(test)]
mod tests;
