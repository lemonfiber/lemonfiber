//! Which services reach the core from behind a fence, which refuses this machine: each asks
//! the operator to let it through. Read from the very inputs the project is written from, so
//! what is asked and what is written are one answer.

use std::collections::{BTreeMap, BTreeSet};

use lemonfiber_manifest::Manifest;

use crate::plugin::{Grant, Installed};
use crate::wiring::Chosen;

/// The grant each service of `installed` needs to reach the core, by its plugin: one for each
/// that tells the core what happened, or draws what its store holds, and runs in the network
/// namespace of a fence of the project `manifest`'s services and `installed`'s, wired as
/// `chosen` settles them with the operator's settings as `setting` answers, come to; for one
/// whose fence no other service leaves an id to as well. Whether it is granted is not asked,
/// nor whose plugin it is.
pub(crate) fn needed(
    manifest: &Manifest,
    installed: &[Installed],
    chosen: &Chosen,
    setting: &dyn Fn(&str) -> Option<String>,
) -> Vec<(String, Grant)> {
    let inputs = super::inputs::read(manifest, installed, chosen, false, setting);
    let inside: BTreeMap<&str, &str> = inputs
        .members
        .iter()
        .filter_map(|standing| Some((standing.id.as_str(), standing.inside.as_deref()?)))
        .collect();
    let behind = |service: &str| {
        let mut seen = BTreeSet::new();
        let mut at = Some(service);
        while let Some(id) = at.filter(|id| seen.insert(*id)) {
            if inputs.fenced.iter().any(|one| one.service == id) {
                return true;
            }
            at = inside.get(id).copied();
        }
        false
    };
    installed
        .iter()
        .flat_map(|one| one.services.iter().map(move |placed| (one, placed)))
        .filter(|(_, placed)| behind(&placed.service))
        .filter_map(|(one, placed)| {
            let capability = crate::plugin::reaches_the_core(one, placed)?;
            Some((
                one.plugin.clone(),
                Grant::of_the_core(&placed.service, capability),
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests;
