//! Which fence a service of the document runs behind, and what the document hands it.

use std::collections::BTreeSet;

use super::super::entry::INSIDE;

/// What the service `service` of the document `text` is handed as `name` in its environment,
/// where it is handed it.
pub(crate) fn environment(text: &str, service: &str, name: &str) -> Option<String> {
    let document: serde_norway::Value = serde_norway::from_str(text).ok()?;
    let handed = document
        .get("services")?
        .get(service)?
        .get("environment")?
        .get(name)?;
    handed.as_str().map(str::to_owned)
}

/// The fence whose network namespace the service `service` of the document `text` runs in, at
/// the end of each service it runs inside; nothing where it runs in no fence's.
pub(crate) fn fence_of(text: &str, service: &str) -> Option<String> {
    let document: serde_norway::Value = serde_norway::from_str(text).ok()?;
    let services = document.get("services")?;
    let mut seen = BTreeSet::new();
    let mut at = service.to_owned();
    while seen.insert(at.clone()) {
        let Some(host) = services
            .get(at.as_str())?
            .get("network_mode")
            .and_then(serde_norway::Value::as_str)
            .and_then(|mode| mode.strip_prefix(INSIDE))
        else {
            break;
        };
        host.clone_into(&mut at);
    }
    services
        .get(at.as_str())?
        .get("environment")?
        .get(crate::fence::HOST_ADDRESSES)
        .map(|_| at)
}
