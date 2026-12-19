//! The siblings a service shares its plugin's one network with: other services of its
//! plugin, each reached on that network by its plugin's services and by nothing else.

use std::collections::BTreeSet;

use crate::schema::{Manifest, Service};
use crate::Violation;

/// Whether each sibling `service` names in `joins` is another service of `manifest`, named
/// once, that speaks, provides, asks and publishes nothing, declares neither `network` nor
/// `egress`, is named by no wiring and is fronted by no adapter.
pub(super) fn joined(manifest: &Manifest, service: &Service, found: &mut Vec<Violation>) {
    let location = format!("service {}.joins", service.id);
    let mut seen = BTreeSet::new();
    for named in &service.joins {
        let refused = |what: &str| Violation {
            location: location.clone(),
            message: format!("names {named}, which {what}"),
        };
        if !seen.insert(named.as_str()) {
            found.push(refused("it names more than once"));
            continue;
        }
        let Some(sibling) = manifest
            .services
            .iter()
            .find(|other| other.id != service.id && other.id == *named)
        else {
            found.push(refused("is no other service of this plugin"));
            continue;
        };
        let names = |of: Option<&str>| of == Some(named.as_str());
        let broken = [
            (!sibling.speaks.is_empty(), "speaks a contract"),
            (!sibling.provides.is_empty(), "provides a capability"),
            (
                manifest
                    .asking
                    .iter()
                    .any(|ask| names(ask.service.as_deref())),
                "asks a capability",
            ),
            (
                sibling.port.is_some() || !sibling.publish.is_empty(),
                "publishes a port",
            ),
            (sibling.network.is_some(), "declares network"),
            (sibling.egress.is_some(), "declares egress"),
            (
                manifest
                    .wirings
                    .iter()
                    .any(|wiring| names(wiring.service.as_deref())),
                "a wiring names",
            ),
            (
                manifest
                    .services
                    .iter()
                    .any(|other| names(other.fronts.as_deref())),
                "an adapter fronts",
            ),
        ];
        found.extend(
            broken
                .into_iter()
                .filter(|(breaks, _)| *breaks)
                .map(|(_, what)| {
                    refused(&format!(
                        "{what}, and a joined sibling is reached by its plugin's services alone"
                    ))
                }),
        );
    }
}

#[cfg(test)]
mod tests;
