//! The project with what some of its services publish kept to this machine.

use super::super::entry::LOOPBACK;
use super::yaml;

/// The document `text` with every port each of `names` publishes on this machine's own
/// interface alone.
pub(crate) fn closed(text: &str, names: &[&str]) -> String {
    let mut document: serde_norway::Value = serde_norway::from_str(text).unwrap_or_default();
    let published = document
        .get_mut("services")
        .and_then(serde_norway::Value::as_mapping_mut)
        .into_iter()
        .flatten()
        .filter(|(named, _)| named.as_str().is_some_and(|named| names.contains(&named)))
        .filter_map(|(_, entry)| entry.get_mut("ports")?.as_sequence_mut());
    for ports in published {
        let mut own: Vec<serde_norway::Value> = Vec::new();
        for port in ports.iter().filter_map(serde_norway::Value::as_str) {
            let mut parts = port.rsplitn(3, ':');
            let (inside, host) = (
                parts.next().unwrap_or_default(),
                parts.next().unwrap_or_default(),
            );
            let port = serde_norway::Value::from(format!("{LOOPBACK}:{host}:{inside}"));
            if !own.contains(&port) {
                own.push(port);
            }
        }
        *ports = own;
    }
    yaml(&document)
}
