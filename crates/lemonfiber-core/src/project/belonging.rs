//! Whom each directory the project mounts into a service belongs to where lemonfiber runs as
//! root, which no service runs as.

use std::collections::BTreeMap;

use lemonfiber_manifest::container::IdVariables;

use super::document::is_a_source;

/// One service's mount of one directory of the configuration or mount tree.
struct Mounted {
    /// The service.
    service: String,
    /// Whether it may write there.
    writes: bool,
    /// The user and group it runs as.
    to: (u32, u32),
}

/// The user and group each directory a service of the document `text` mounts from the
/// configuration or mount tree belongs to, by the directory as the engine is handed it:
/// those of the service that writes there, the one the directory is named for before any
/// other, and of the first that reads there where none writes. A service runs as its entry's
/// user, or as the pair its entry holds in the variables `named` gives it, or else as
/// `otherwise`.
pub(crate) fn belonging(
    text: &str,
    otherwise: (u32, u32),
    named: &BTreeMap<String, IdVariables>,
) -> BTreeMap<String, (u32, u32)> {
    let mut mounts: BTreeMap<String, Vec<Mounted>> = BTreeMap::new();
    let document: serde_norway::Value = serde_norway::from_str(text).unwrap_or_default();
    let services = document
        .get("services")
        .and_then(serde_norway::Value::as_mapping);
    for (name, entry) in services.into_iter().flatten() {
        let service = name.as_str().unwrap_or_default();
        let to = runs_as(entry, named.get(service)).unwrap_or(otherwise);
        let volumes = entry
            .get("volumes")
            .and_then(serde_norway::Value::as_sequence);
        for volume in volumes.into_iter().flatten().filter_map(|one| one.as_str()) {
            let mut parts = volume.split(':');
            let source = parts.next().unwrap_or_default();
            if is_a_source(source) {
                mounts
                    .entry(source.replace("$$", "$"))
                    .or_default()
                    .push(Mounted {
                        service: service.to_owned(),
                        writes: parts.nth(1) != Some("ro"),
                        to,
                    });
            }
        }
    }
    mounts
        .into_iter()
        .filter_map(|(source, mounted)| {
            let named = source.split('/').nth(2).unwrap_or_default();
            let whose = mounted
                .iter()
                .min_by_key(|one| (!one.writes, one.service != named))?;
            Some((source, whose.to))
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
