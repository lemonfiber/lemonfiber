//! Whom each directory the project mounts into a service belongs to where lemonfiber runs as
//! root, which no service runs as.

use std::collections::BTreeMap;

use lemonfiber_manifest::container::IdVariables;

use super::document::is_a_source;

/// The user and group each directory a service of the document `text` mounts from the
/// configuration or mount tree belongs to, by the directory as the engine is handed it:
/// those of its holder, as [`holders`] chooses it. A service runs as its entry's user, or as
/// the pair its entry holds in the variables `named` gives it, or else as `otherwise`.
pub(crate) fn belonging(
    text: &str,
    otherwise: (u32, u32),
    named: &BTreeMap<String, IdVariables>,
) -> BTreeMap<String, (u32, u32)> {
    let document: serde_norway::Value = serde_norway::from_str(text).unwrap_or_default();
    holders(text)
        .into_iter()
        .map(|(source, service)| {
            let entry = document
                .get("services")
                .and_then(|services| services.get(service.as_str()));
            let runs = entry.and_then(|entry| runs_as(entry, named.get(&service)));
            (source, runs.unwrap_or(otherwise))
        })
        .collect()
}

/// The service each directory the document `text` mounts from the configuration or mount
/// tree belongs to, by the directory as the engine is handed it: the one that writes there,
/// the one the directory is named for before any other, and the first that reads there where
/// none writes.
pub(crate) fn holders(text: &str) -> BTreeMap<String, String> {
    let mut mounts: BTreeMap<String, Vec<(String, bool)>> = BTreeMap::new();
    let document: serde_norway::Value = serde_norway::from_str(text).unwrap_or_default();
    let services = document
        .get("services")
        .and_then(serde_norway::Value::as_mapping);
    for (name, entry) in services.into_iter().flatten() {
        let service = name.as_str().unwrap_or_default();
        let volumes = entry
            .get("volumes")
            .and_then(serde_norway::Value::as_sequence);
        for volume in volumes.into_iter().flatten().filter_map(|one| one.as_str()) {
            let mut parts = volume.split(':');
            let source = parts.next().unwrap_or_default();
            if is_a_source(source) {
                let writes = parts.nth(1) != Some("ro");
                mounts
                    .entry(source.replace("$$", "$"))
                    .or_default()
                    .push((service.to_owned(), writes));
            }
        }
    }
    mounts
        .into_iter()
        .filter_map(|(source, mounted)| {
            let named = source.split('/').nth(2).unwrap_or_default();
            let holder = mounted
                .into_iter()
                .min_by_key(|(service, writes)| (!writes, service != named))?;
            Some((source, holder.0))
        })
        .collect()
}

/// The user and group the service whose entry is `entry` runs as, where the entry says: its
/// container's user, or the pair its image is handed in `variables`.
fn runs_as(entry: &serde_norway::Value, variables: Option<&IdVariables>) -> Option<(u32, u32)> {
    let id = |text: &str| text.parse::<u32>().ok();
    let held = |key: &str| id(entry.get("environment")?.get(key)?.as_str()?);
    entry.get("user").map_or_else(
        || {
            let variables = variables?;
            held(&variables.uid_env).zip(held(&variables.gid_env))
        },
        |user| {
            let (uid, gid) = user.as_str()?.split_once(':')?;
            id(uid).zip(id(gid))
        },
    )
}

#[cfg(test)]
mod tests;
