//! What a restart reaches of the project, and which of it waits for a service whose
//! container was never created.
//!
//! The program running the project restarts the services it is named and every one restarted
//! with them, or everything the active profiles hold where it is named none. It waits for
//! each service another of those is restarted with, and stops part of the way through where
//! that one has no container.

use std::collections::{BTreeMap, BTreeSet};

use super::document::{Restarted, layered};

/// Each service a restart of `named`, or of everything `profiles` start where it names none,
/// reaches of the project `documents` layer, the first of them the project's own, that waits
/// for one `held` holds no container of, and each of those it waits for.
pub(crate) fn unmet(
    documents: &[String],
    profiles: &BTreeSet<String>,
    named: &[String],
    held: &BTreeSet<String>,
) -> BTreeMap<String, Vec<String>> {
    let services = layered(documents);
    let reached = reached(&services, profiles, named);
    services
        .iter()
        .filter(|(service, _)| reached.contains(service.as_str()))
        .map(|(service, one)| {
            let missing = one
                .waited()
                .filter(|on| reached.contains(on.as_str()) && !held.contains(*on))
                .cloned()
                .collect();
            (service.clone(), missing)
        })
        .filter(|(_, missing): &(String, Vec<String>)| !missing.is_empty())
        .collect()
}

/// Every service a restart of `named`, or of everything where it names none, restarts of
/// those `profiles` start among `services`.
fn reached<'a>(
    services: &'a BTreeMap<String, Restarted>,
    profiles: &BTreeSet<String>,
    named: &'a [String],
) -> BTreeSet<&'a str> {
    let active = || {
        services
            .iter()
            .filter(|(_, one)| one.active(profiles))
            .map(|(service, one)| (service.as_str(), one))
    };
    if named.is_empty() {
        return active().map(|(service, _)| service).collect();
    }
    let mut reached: BTreeSet<&str> = named.iter().map(String::as_str).collect();
    loop {
        let more: Vec<&str> = active()
            .filter(|(service, one)| {
                !reached.contains(service) && one.waited().any(|on| reached.contains(on.as_str()))
            })
            .map(|(service, _)| service)
            .collect();
        if more.is_empty() {
            return reached;
        }
        reached.extend(more);
    }
}

#[cfg(test)]
mod tests;
