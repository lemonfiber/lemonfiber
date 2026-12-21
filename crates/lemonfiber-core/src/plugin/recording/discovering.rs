//! The link-local discovery each service of a plugin declares it sends whatever its
//! settings say, as the fence its recording holds it inside is handed it to drop.

use std::collections::{BTreeMap, BTreeSet};

use lemonfiber_plugin::Manifest;

/// What separates the kind of a discovery entry from the entry, as a fence reads it.
const KIND: char = ':';

/// What separates one discovery entry from the next, as a fence reads them.
const BETWEEN: &str = ",";

/// Each service of a plugin whose fence is handed discovery, by its id, with the entries
/// it is handed.
pub(crate) type Discovered = BTreeMap<String, String>;

/// Each service of `manifest` whose fence holds a service declaring discovery, by its id,
/// with every entry of each service it holds as the fence reads them: `<kind>:<entry>`,
/// separated by commas. A service running in the network of the one it fronts is held by
/// that one's fence.
pub(crate) fn discovered(manifest: &Manifest) -> Discovered {
    let mut held: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for service in &manifest.services {
        let holder = service
            .fronts
            .as_deref()
            .filter(|_| {
                service
                    .network
                    .as_ref()
                    .is_some_and(|network| network.fronted)
            })
            .unwrap_or(&service.id);
        for (kind, entries) in &service.discovery {
            held.entry(holder)
                .or_default()
                .extend(entries.iter().map(|entry| format!("{kind}{KIND}{entry}")));
        }
    }
    held.into_iter()
        .filter(|(_, entries)| !entries.is_empty())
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
