//! What the services of a document mount from the trees beneath the project directory.

use super::entries;
use crate::project::entry::{CONFIGURATION_TREE, MOUNT_TREE};

/// Each directory a service of the document `text` mounts from the configuration or mount
/// tree beneath the project directory, by the service it is mounted into, as the engine
/// is handed it.
pub(crate) fn sources(text: &str) -> Vec<(String, String)> {
    entries(text)
        .iter()
        .flat_map(|(service, entry)| {
            volumes(entry)
                .filter_map(|volume| volume.split(':').next())
                .filter(|source| is_a_source(source))
                .map(move |source| (service.clone(), source.replace("$$", "$")))
        })
        .collect()
}

/// Each directory of `service`'s own mount tree the document `text` mounts into it, with the
/// path inside its container it is mounted at.
pub(crate) fn mounts(text: &str, service: &str) -> Vec<(String, String)> {
    let own = format!("./{MOUNT_TREE}/{service}/");
    entries(text)
        .iter()
        .filter(|(name, _)| name == service)
        .flat_map(|(_, entry)| volumes(entry))
        .filter_map(|volume| {
            let volume = volume.replace("$$", "$");
            let mut parts = volume.split(':');
            let (from, at) = (parts.next()?, parts.next()?);
            from.starts_with(&own)
                .then(|| (from.to_owned(), at.to_owned()))
        })
        .collect()
}

/// Each mount `entry` writes as one line.
fn volumes(entry: &serde_json::Value) -> impl Iterator<Item = &str> {
    let volumes = entry.get("volumes").and_then(serde_json::Value::as_array);
    volumes
        .into_iter()
        .flatten()
        .filter_map(serde_json::Value::as_str)
}

/// Whether a mount's `source` lies in the configuration or mount tree beneath the project
/// directory.
pub(in crate::project) fn is_a_source(source: &str) -> bool {
    [CONFIGURATION_TREE, MOUNT_TREE].iter().any(|tree| {
        source
            .strip_prefix("./")
            .and_then(|beneath| beneath.strip_prefix(tree))
            .is_some_and(|rest| rest.starts_with('/'))
    })
}
