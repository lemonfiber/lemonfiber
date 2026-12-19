//! The siblings a service shares its plugin's one network with: other services of its
//! plugin, each reached on that network by its plugin's services and by nothing else.

use std::collections::BTreeSet;

use lemonfiber_manifest::container::{Network, VIA};

use crate::schema::{Manifest, Service};
use crate::Violation;

/// Whether `service` declaring `joins` keeps a network namespace of its own, and whether
/// each sibling it names is another service of `manifest`, named once, that speaks,
/// provides, asks and publishes nothing, declares neither `network` nor `egress`, is named
/// by no wiring and is fronted by no adapter.
pub(super) fn joined(manifest: &Manifest, service: &Service, found: &mut Vec<Violation>) {
    let location = format!("service {}.joins", service.id);
    if !service.joins.is_empty() {
        found.extend(shared(service, &manifest.services).map(|what| Violation {
            location: location.clone(),
            message: format!(
                "is declared on a service that {what}, a network services outside this \
                 plugin share, and a joined sibling is reached by its plugin's services alone"
            ),
        }));
    }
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

/// Each way the network namespace of `service`, one of `services`, is shared beyond its
/// plugin: it runs inside another's, or every service taking `network.via` runs inside its.
fn shared(service: &Service, services: &[Service]) -> impl Iterator<Item = String> {
    let network = service.network.as_ref();
    let via = network.and_then(Network::via);
    let guarded = |capability: &str| VIA.contains(&capability);
    let speaking = |one: &Service| {
        one.speaks
            .iter()
            .filter_map(|spoken| lemonfiber_contract::capability_of(spoken))
            .any(guarded)
    };
    let hosting = service.provides.iter().any(|provided| guarded(provided))
        || (service.fronts.is_none() && speaking(service))
        || services.iter().any(|adapter| {
            adapter.id != service.id
                && adapter.fronts.as_deref() == Some(service.id.as_str())
                && speaking(adapter)
        });
    [
        via.map(|via| format!("runs inside the network of the service filling {via}")),
        network
            .is_some_and(|network| network.fronted)
            .then(|| "runs inside the network of the guard it fronts".to_owned()),
        hosting.then(|| {
            format!(
                "holds the network every service taking network.via = {} runs inside",
                VIA.join(" or ")
            )
        }),
    ]
    .into_iter()
    .flatten()
}

#[cfg(test)]
mod tests;
