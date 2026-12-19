//! The records a stack keeps of the services it dropped.

use std::collections::BTreeSet;

use super::Violation;
use crate::{Manifest, Removed};

/// Everything a record of a dropped service has to get right.
///
/// Chained the way a service's rules are, and for the same reason: a fork that
/// recorded a removal badly should be told everything about it at once rather than
/// once per run.
pub(super) fn checked(manifest: &Manifest, found: &mut Vec<Violation>) {
    let declared: BTreeSet<&str> = manifest
        .services
        .iter()
        .map(|service| service.id.as_str())
        .collect();
    let recorded: BTreeSet<&str> = manifest
        .removed
        .iter()
        .map(|removed| removed.id.as_str())
        .collect();

    let mut seen = BTreeSet::new();
    for removed in &manifest.removed {
        let repeated = (!seen.insert(removed.id.clone()))
            .then(|| "another removal already has this id".to_owned());

        let faults = repeated
            .into_iter()
            .chain(gone(removed, &declared))
            .chain(dated(removed))
            .chain(explained(removed))
            .chain(replaced(removed, &declared, &recorded));

        let location = format!("removed {}", removed.id);
        found.extend(faults.map(|message| Violation {
            location: location.clone(),
            message,
        }));
    }
}

/// A service recorded as removed is not also declared.
///
/// The two records contradict each other outright, and the contradiction is silent
/// where it matters most: an operator asking what became of a service would be told
/// it went, while the stack goes on starting it.
fn gone(removed: &Removed, declared: &BTreeSet<&str>) -> Option<String> {
    declared
        .contains(removed.id.as_str())
        .then(|| "is recorded as removed and is still declared as a service".to_owned())
}

/// A removal says which stack version stopped carrying it.
///
/// Emptiness rather than shape. The manifest validates neither `stack_version` nor
/// `min_cli_version` as semantic versions, and a rule here that parsed one would be
/// stricter about the past than the contract is about the present — so what is checked
/// is that the record names something, since a record that cannot be placed in the
/// stack's own history answers *when did this go* with nothing.
fn dated(removed: &Removed) -> Option<String> {
    removed
        .removed_in
        .trim()
        .is_empty()
        .then(|| "records no stack version it went in".to_owned())
}

/// A removal says why, in something more than an empty string.
///
/// Emptiness rather than presence, because presence is what the parse already
/// guarantees and an empty reason is the shape a record takes when somebody filled
/// the table in to satisfy it. The requirement is that the reason is recorded; a
/// field holding nothing records nothing.
fn explained(removed: &Removed) -> Option<String> {
    removed
        .reason
        .trim()
        .is_empty()
        .then(|| "records no reason for going".to_owned())
}

/// A replacement, where one is named, is something this stack knows about.
///
/// Either a service it declares or another service it recorded as removed — the
/// second because replacements chain, and a stack that dropped the thing that
/// replaced the thing it dropped has told the truth twice. A name that is neither
/// points an operator at nothing, which is worse than recording no replacement at
/// all, since it reads as an answer.
fn replaced(
    removed: &Removed,
    declared: &BTreeSet<&str>,
    recorded: &BTreeSet<&str>,
) -> Option<String> {
    let named = removed.replaced_by.as_deref()?;
    if named.trim().is_empty() {
        return Some("names an empty replacement rather than none at all".to_owned());
    }
    if named == removed.id {
        return Some("is recorded as having replaced itself".to_owned());
    }
    (!declared.contains(named) && !recorded.contains(named)).then(|| {
        format!("says {named} replaced it, and this stack neither declares nor records that")
    })
}
