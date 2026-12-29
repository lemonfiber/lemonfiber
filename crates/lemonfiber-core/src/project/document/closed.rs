//! The project with some of its services reached from this machine and one another alone.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::super::entry::{INSIDE, LOOPBACK};
use super::{read, yaml};

/// The document `text` with every port each of `names` publishes on this machine's own
/// interface alone, and each of them on the networks no other service joins alone; with
/// those networks.
///
/// # Errors
///
/// Naming the first of `names` that runs inside the network of a service that is none of
/// them, which publishes for it.
pub(crate) fn closed(text: &str, names: &[String]) -> Result<(String, BTreeSet<String>), String> {
    let mut document: Value = read(text);
    let own = own_networks(&document, names);
    let services = document
        .get_mut("services")
        .and_then(Value::as_object_mut)
        .into_iter()
        .flatten()
        .filter(|(named, _)| names.contains(named));
    for (service, entry) in services {
        let host = entry
            .get("network_mode")
            .and_then(Value::as_str)
            .and_then(|mode| mode.strip_prefix(INSIDE));
        if let Some(host) = host.filter(|host| !names.iter().any(|one| one == host)) {
            return Err(format!("{service} runs inside the network of {host}"));
        }
        kept_in(entry, &own);
        published_here(entry);
        unprofiled(entry);
    }
    Ok((yaml(&document), own))
}

/// Each network of `document` that services of `names` alone join.
fn own_networks(document: &Value, names: &[String]) -> BTreeSet<String> {
    let mut joined: BTreeMap<&str, bool> = BTreeMap::new();
    let services = document.get("services").and_then(Value::as_object);
    for (service, entry) in services.into_iter().flatten() {
        for network in entry.get("networks").map(named).unwrap_or_default() {
            *joined.entry(network).or_insert(true) &= names.contains(service);
        }
    }
    joined
        .into_iter()
        .filter(|(_, own)| *own)
        .map(|(network, _)| network.to_owned())
        .collect()
}

/// Each network `networks` names, as a list or each with how it is joined.
fn named(networks: &Value) -> Vec<&str> {
    match networks {
        Value::Array(names) => names.iter().filter_map(Value::as_str).collect(),
        Value::Object(joined) => joined.keys().map(String::as_str).collect(),
        _ => Vec::new(),
    }
}

/// Leave `entry` on the networks of `own` it joins, and on none where it joins none of them.
fn kept_in(entry: &mut Value, own: &BTreeSet<String>) {
    let left = match entry.get_mut("networks") {
        Some(Value::Array(names)) => {
            names.retain(|name| name.as_str().is_some_and(|name| own.contains(name)));
            names.len()
        }
        Some(Value::Object(joined)) => {
            joined.retain(|network, _| own.contains(network));
            joined.len()
        }
        _ => return,
    };
    if let (0, Some(entry)) = (left, entry.as_object_mut()) {
        entry.remove("networks");
        entry.insert("network_mode".to_owned(), Value::from("none"));
    }
}

/// Take `entry` out of every profile, one it is held back under included: what starts it here
/// names it.
fn unprofiled(entry: &mut Value) {
    if let Some(entry) = entry.as_object_mut() {
        entry.remove("profiles");
    }
}

/// Publish every port of `entry` on this machine's own interface alone.
fn published_here(entry: &mut Value) {
    let Some(ports) = entry.get_mut("ports").and_then(Value::as_array_mut) else {
        return;
    };
    let mut own: Vec<Value> = Vec::new();
    for port in ports.iter().filter_map(Value::as_str) {
        let mut read = port.rsplitn(3, ':');
        let (inside, host) = (
            read.next().unwrap_or_default(),
            read.next().unwrap_or_default(),
        );
        let port = Value::from(format!("{LOOPBACK}:{host}:{inside}"));
        if !own.contains(&port) {
            own.push(port);
        }
    }
    *ports = own;
}
