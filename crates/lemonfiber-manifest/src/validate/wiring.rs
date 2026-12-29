//! Checking the links a manifest declares between its own services.
//!
//! Apart from the rules about a service because the subject is different: a service
//! is checked against itself, and a link is checked against the two services it
//! joins and against what they say they can do. The one rule that spans both halves
//! is here too, because it is about a link — an ordering edge names a service, so it
//! is a by-name link and has to be declared as one.

use std::collections::{BTreeMap, BTreeSet};

use super::{is_core_name, Violation};
use crate::{Manifest, Service, Wiring, ITSELF};

/// Every link between two services, and the rule that holds the two halves together.
pub(super) fn check(manifest: &Manifest, found: &mut Vec<Violation>) {
    let services: BTreeMap<&str, &Service> = manifest
        .services
        .iter()
        .map(|service| (service.id.as_str(), service))
        .collect();

    let mut seen: BTreeSet<(&str, &str, &str)> = BTreeSet::new();
    for wiring in &manifest.wirings {
        let faults = ends(wiring, &services)
            .into_iter()
            .chain(one_end(wiring))
            .chain(asked(wiring, &services))
            .chain(named(wiring))
            .chain(once(wiring, &mut seen));

        let location = format!("wiring by {}", wiring.by);
        found.extend(faults.map(|message| Violation {
            location: location.clone(),
            message,
        }));
    }
}

/// Every end a link names is a service this stack declares, and is not its own end; what a
/// choice of filler is made for may be lemonfiber itself.
fn ends(wiring: &Wiring, services: &BTreeMap<&str, &Service>) -> Vec<String> {
    let unknown = |field: &str, named: &str| {
        (!services.contains_key(named))
            .then(|| format!("{field} names {named}, which is not a service"))
    };
    let itself = |field: &str, named: &str| {
        (named == wiring.by)
            .then(|| format!("{field} names the service it runs from; nothing wires to itself"))
    };
    unknown("by", &wiring.by)
        .filter(|_| wiring.by != ITSELF || wiring.filled_by.is_none())
        .into_iter()
        .chain(
            wiring
                .to
                .iter()
                .flat_map(|to| unknown("to", to).into_iter().chain(itself("to", to))),
        )
        .chain(wiring.filled_by.iter().flat_map(|filler| {
            unknown("filled_by", filler)
                .into_iter()
                .chain(itself("filled_by", filler))
        }))
        .collect()
}

/// A link asks for a capability or names a service, and carries exactly one of them.
///
/// Both is an ask whose answer was decided in advance, which is a name written the
/// long way. Neither is a link to nowhere.
fn one_end(wiring: &Wiring) -> Vec<String> {
    match (wiring.asks.as_deref(), wiring.to.as_deref()) {
        (Some(_), Some(_)) => vec![
            "asks for a capability and names a service; a wiring does one or the other".to_owned(),
        ],
        (None, None) => vec!["neither asks for a capability nor names a service".to_owned()],
        _ => Vec::new(),
    }
}

/// What an ask has to get right, including the claimant it chose where it chose one.
fn asked(wiring: &Wiring, services: &BTreeMap<&str, &Service>) -> Vec<String> {
    let Some(asks) = wiring.asks.as_deref() else {
        return Vec::new();
    };
    let shape = (!is_core_name(asks))
        .then(|| format!("asks for {asks}, which is not a core capability name"));
    let each = wiring.each.then(|| {
        "asks for every filler; a stack's ask reaches one, and only a plugin's ask may reach each"
            .to_owned()
    });
    shape
        .into_iter()
        .chain(each)
        .chain(chosen(wiring, asks, services))
        .collect()
}

/// What choosing a claimant has to get right: a reason, and a service that claims it, or
/// one that runs only at the times it names, whose claim comes with the plugin that moves
/// in its place.
fn chosen(wiring: &Wiring, asks: &str, services: &BTreeMap<&str, &Service>) -> Vec<String> {
    let Some(filler) = wiring.filled_by.as_deref() else {
        return Vec::new();
    };
    let unreasoned = said(wiring.why.as_deref())
        .is_none()
        .then(|| format!("chooses {filler} and does not say why"));
    let declares = services.get(filler).is_some_and(|service| {
        service.schedule.is_some() || service.provides.iter().any(|one| one == asks)
    });
    let unclaimed =
        (!declares).then(|| format!("chooses {filler} to fill {asks}, which it does not provide"));
    unreasoned.into_iter().chain(unclaimed).collect()
}

/// What a by-name link has to get right, and what only an ask may say.
fn named(wiring: &Wiring) -> Vec<String> {
    let Some(to) = wiring.to.as_deref() else {
        return Vec::new();
    };
    let unreasoned = said(wiring.why.as_deref())
        .is_none()
        .then(|| format!("names {to} and does not say why; the exception has to say it is one"));
    let asked_only = [
        ("each", wiring.each),
        ("filled_by", wiring.filled_by.is_some()),
    ]
    .into_iter()
    .filter(|(_, present)| *present)
    .map(|(field, _)| format!("carries {field}, which says something only an ask can say"));
    unreasoned.into_iter().chain(asked_only).collect()
}

/// One link per pair of ends, so a stack cannot say the same thing twice.
fn once<'a>(
    wiring: &'a Wiring,
    seen: &mut BTreeSet<(&'a str, &'a str, &'a str)>,
) -> Option<String> {
    let (kind, far) = match (wiring.asks.as_deref(), wiring.to.as_deref()) {
        (Some(asks), None) => ("asks", asks),
        (None, Some(to)) => ("to", to),
        _ => return None,
    };
    (!seen.insert((wiring.by.as_str(), kind, far))).then(|| format!("names {far} more than once"))
}

/// A reason that is a reason, rather than a field somebody filled in.
fn said(why: Option<&str>) -> Option<&str> {
    why.map(str::trim).filter(|reason| !reason.is_empty())
}

#[cfg(test)]
mod tests;
