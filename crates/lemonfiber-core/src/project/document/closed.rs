//! The project with what some of its services publish kept to this machine.

use super::super::entry::LOOPBACK;
use super::{read, yaml};
use serde_json::Value;

/// The document `text` with every port each of `names` publishes on this machine's own
/// interface alone.
pub(crate) fn closed(text: &str, names: &[&str]) -> String {
    let mut document: Value = read(text);
    let published = document
        .get_mut("services")
        .and_then(Value::as_object_mut)
        .into_iter()
        .flatten()
        .filter(|(named, _)| names.contains(&named.as_str()))
        .filter_map(|(_, entry)| entry.get_mut("ports")?.as_array_mut());
    for ports in published {
        let mut own: Vec<Value> = Vec::new();
        for port in ports.iter().filter_map(Value::as_str) {
            let mut parts = port.rsplitn(3, ':');
            let (inside, host) = (
                parts.next().unwrap_or_default(),
                parts.next().unwrap_or_default(),
            );
            let port = Value::from(format!("{LOOPBACK}:{host}:{inside}"));
            if !own.contains(&port) {
                own.push(port);
            }
        }
        *ports = own;
    }
    yaml(&document)
}
