//! The services of a project that do one thing and end.

use std::collections::{BTreeMap, BTreeSet};

use serde_norway::Value;

/// Each service of `documents`, a later one over an earlier, that the engine does not start again
/// once it ended well: that one is done, where any other is started again for as long as nobody
/// stops it.
pub(crate) fn ending(documents: &[String]) -> BTreeSet<String> {
    let mut kept: BTreeMap<String, bool> = BTreeMap::new();
    for text in documents {
        let document: Value = serde_norway::from_str(text).unwrap_or_default();
        let services = document.get("services").and_then(Value::as_mapping);
        for (service, entry) in services.into_iter().flatten() {
            let one = kept
                .entry(service.as_str().unwrap_or_default().to_owned())
                .or_default();
            *one = starts_again(entry).unwrap_or(*one);
        }
    }
    let ends = kept.into_iter().filter(|(_, kept)| !kept);
    ends.map(|(service, _)| service).collect()
}

/// Whether the engine starts what `entry` declares again after it ended well, where that says.
fn starts_again(entry: &Value) -> Option<bool> {
    let always = |policy: &Value| matches!(policy.as_str(), Some("always" | "unless-stopped"));
    let deployed = |policy: &Value| {
        let on = policy.get("condition").and_then(Value::as_str);
        !matches!(on, Some("none" | "on-failure"))
    };
    entry
        .get("restart")
        .map(always)
        .or_else(|| Some(deployed(entry.get("deploy")?.get("restart_policy")?)))
}

#[cfg(test)]
mod tests;
