//! What a restart reaches of the project, and which of it waits for a service whose
//! container was never created.
//!
//! The program running the project restarts the services it is named and every one restarted
//! with them, or everything the active profiles hold where it is named none. It waits for
//! each service another of those is restarted with, and stops part of the way through where
//! that one has no container.

use std::collections::{BTreeMap, BTreeSet};

use serde_norway::Value;

/// What the project and the files layered over it say of one service.
#[derive(Debug, Default)]
struct Restarted {
    /// The profiles it sits in: none where it runs with every one.
    profiles: BTreeSet<String>,
    /// Each service it depends on, and whether it is restarted with that one and waits for
    /// it.
    with: BTreeMap<String, bool>,
}

impl Restarted {
    /// Whether one of `profiles` starts it.
    fn active(&self, profiles: &BTreeSet<String>) -> bool {
        self.profiles.is_empty() || !self.profiles.is_disjoint(profiles)
    }

    /// Each service it is restarted with and waits for.
    fn waited(&self) -> impl Iterator<Item = &String> {
        self.with
            .iter()
            .filter(|(_, waits)| **waits)
            .map(|(service, _)| service)
    }
}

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

/// What `documents` say of each service, a later one over an earlier.
fn layered(documents: &[String]) -> BTreeMap<String, Restarted> {
    let mut services: BTreeMap<String, Restarted> = BTreeMap::new();
    for text in documents {
        let document: Value = serde_norway::from_str(text).unwrap_or_default();
        for (service, entry) in document
            .get("services")
            .and_then(Value::as_mapping)
            .into_iter()
            .flatten()
        {
            let one = services
                .entry(service.as_str().unwrap_or_default().to_owned())
                .or_default();
            one.profiles.extend(
                entry
                    .get("profiles")
                    .and_then(Value::as_sequence)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(str::to_owned),
            );
            one.with.extend(
                entry
                    .get("depends_on")
                    .and_then(Value::as_mapping)
                    .into_iter()
                    .flatten()
                    .filter_map(|(on, how)| Some((on.as_str()?.to_owned(), waits(how)))),
            );
        }
    }
    services
}

/// Whether a service depending on another as `how` says is restarted with it and waits for
/// more than that it was started.
fn waits(how: &Value) -> bool {
    let said = |key: &str| how.get(key).and_then(Value::as_bool);
    said("restart") == Some(true)
        && said("required") != Some(false)
        && how.get("condition").and_then(Value::as_str) != Some("service_started")
}

#[cfg(test)]
mod tests;
