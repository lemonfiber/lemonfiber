//! The hosts outside the stack a service names stand-ins for, and the bundle it trusts.

use std::path::{Component, Path};

use lemonfiber_manifest::container::egressed::is_host;
use lemonfiber_manifest::container::MEDIA;

use crate::schema::{Manifest, Service};
use crate::standing_in::beneath;
use crate::Violation;

/// Whether each host `service` names a stand-in for is a DNS name that no party and no
/// service of the plugin answers to, its file a path beneath the plugin's source, and the
/// bundle it trusts an absolute path.
pub(super) fn stood(manifest: &Manifest, service: &Service, found: &mut Vec<Violation>) {
    let location = format!("service {}.stand_ins", service.id);
    let parties = if service.stand_ins.is_empty() {
        Vec::new()
    } else {
        lemonfiber_contract::capabilities::parties(&MEDIA.map(str::to_owned))
    };
    for (host, file) in &service.stand_ins {
        let answering = parties
            .iter()
            .find(|party| party.host == host)
            .map(|party| format!("the {}", party.named))
            .or_else(|| {
                manifest
                    .services
                    .iter()
                    .any(|one| one.id == *host)
                    .then(|| format!("the plugin's service {host}"))
            });
        if let Some(answering) = answering {
            found.push(Violation {
                location: location.clone(),
                message: format!(
                    "names {host}, a name {answering} answers to inside the recording"
                ),
            });
        } else if !is_host(host) {
            found.push(Violation {
                location: location.clone(),
                message: format!("names {host}, which is not a DNS name"),
            });
        }
        if !beneath(file) {
            found.push(Violation {
                location: location.clone(),
                message: format!(
                    "stands in for {host} with {file}, which is not a path beneath the \
                     plugin's source"
                ),
            });
        }
    }
    if let Some(trusts) = &service.trusts {
        if !absolute(trusts) {
            found.push(Violation {
                location: format!("service {}.trusts", service.id),
                message: format!("is {trusts}, which is not an absolute path inside the container"),
            });
        }
    }
}

/// Whether `path` begins at the root and names nothing above where it is.
fn absolute(path: &str) -> bool {
    path.starts_with('/')
        && Path::new(path)
            .components()
            .all(|component| !matches!(component, Component::ParentDir))
        && path.len() > 1
}

#[cfg(test)]
mod tests;
