//! The link-local discovery each service of a plugin declares it sends whatever its
//! settings say, as the fence its recording holds it inside is handed it to drop.

use std::collections::{BTreeMap, BTreeSet};

use lemonfiber_plugin::Manifest;

/// What separates the kind of a discovery entry from the entry, as a fence reads it.
const KIND: char = ':';

/// What separates one discovery entry from the next, as a fence reads them.
const BETWEEN: &str = ",";

/// One service declaring discovery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Discovering {
    /// Its id.
    service: String,
    /// The service it fronts from inside that one's network, where it does.
    within: Option<String>,
    /// Each entry it declares as the fence reads it, `<kind>:<entry>`.
    entries: BTreeSet<String>,
}

/// Each service of `manifest` declaring discovery, with what it declares.
pub(crate) fn discovered(manifest: &Manifest) -> Vec<Discovering> {
    manifest
        .services
        .iter()
        .map(|service| Discovering {
            service: service.id.clone(),
            within: service.fronts.clone().filter(|_| {
                service
                    .network
                    .as_ref()
                    .is_some_and(|network| network.fronted)
            }),
            entries: service
                .discovery
                .iter()
                .flat_map(|(kind, entries)| {
                    entries
                        .iter()
                        .map(move |entry| format!("{kind}{KIND}{entry}"))
                })
                .collect(),
        })
        .filter(|one| !one.entries.is_empty())
        .collect()
}

/// What each fence of a run starting `running` drops, by the id of the service it answers
/// to, as the fence reads it: each entry of each running service it holds, and nothing of a
/// service the run does not start. A service running in the network of the one it fronts
/// is held by that one's fence, where the run starts that one too.
pub(crate) fn dropped(discovered: &[Discovering], running: &[&str]) -> BTreeMap<String, String> {
    let mut held: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for one in discovered
        .iter()
        .filter(|one| running.contains(&one.service.as_str()))
    {
        let holder = one
            .within
            .as_deref()
            .filter(|within| running.contains(within))
            .unwrap_or(&one.service);
        held.entry(holder)
            .or_default()
            .extend(one.entries.iter().map(String::as_str));
    }
    held.into_iter()
        .map(|(holder, entries)| {
            (
                holder.to_owned(),
                entries.into_iter().collect::<Vec<_>>().join(BETWEEN),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests;
