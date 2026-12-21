//! The hosts outside the stack a service names stand-ins for, and the bundle it trusts.

use std::path::{Component, Path};

use lemonfiber_manifest::container::egressed::{is_host, wildcard_suffix};
use lemonfiber_manifest::container::{is_variable, UserMode, MEDIA, RESERVED, UNVARIABLE};

use crate::schema::{Manifest, Service};
use crate::standing_in::beneath;
use crate::Violation;

/// Whether each host `service` names a stand-in for is a DNS name, or `*.` before one, that
/// no party and no service of the plugin answers to, its file a path beneath the plugin's
/// source, and the bundle it trusts an absolute path.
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
        } else if !wildcard_suffix(host).map_or_else(|| is_host(host), is_host) {
            found.push(Violation {
                location: location.clone(),
                message: format!(
                    "names {host}, which is neither a DNS name nor `*.` followed by one"
                ),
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

/// Whether each variable `service` is told a stand-in's address in is named as a variable
/// is, is none lemonfiber writes and none its `env` declares, and names a host the
/// `stand_ins` of the service or of the one it fronts names.
pub(super) fn told(manifest: &Manifest, service: &Service, found: &mut Vec<Violation>) {
    let fronted = service
        .fronts
        .as_deref()
        .and_then(|fronts| manifest.services.iter().find(|one| one.id == fronts));
    let ids = service.user_mode.as_ref().and_then(UserMode::ids_in);
    for (name, host) in &service.stand_in_env {
        let location = format!("service {}.stand_in_env.{name}", service.id);
        let mut refused = |message: String| {
            found.push(Violation {
                location: location.clone(),
                message,
            });
        };
        if !is_variable(name) {
            refused(UNVARIABLE.to_owned());
        }
        if RESERVED.contains(&name.as_str())
            || ids.is_some_and(|ids| ids.uid_env == *name || ids.gid_env == *name)
        {
            refused(format!("{name} is lemonfiber's to write"));
        }
        if service.env.contains_key(name) {
            refused(format!(
                "{name} is declared in env too, and a variable told a stand-in's address is \
                 set in a recording alone"
            ));
        }
        if wildcard_suffix(host).is_some() {
            refused(format!(
                "names {host}, which stands for many names, and a variable is told one address"
            ));
        }
        let stood = std::iter::once(service)
            .chain(fronted)
            .any(|one| one.stand_ins.contains_key(host));
        if !stood {
            refused(format!(
                "names {host}, which neither the service's stand_ins nor those of the service \
                 it fronts name"
            ));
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
