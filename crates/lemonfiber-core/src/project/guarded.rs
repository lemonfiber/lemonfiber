//! What the project writes behind a fence or beside an egress, read from the very inputs it
//! is written from, so what the engine is asked before a start and what the start writes
//! are one answer.

use std::collections::{BTreeMap, BTreeSet};

use lemonfiber_manifest::Manifest;

use super::entry::mounted_at;
use super::Reading;
use crate::plugin::Installed;
use crate::topology::Placed;
use crate::wiring::Chosen;

/// The services a project writes behind a fence or beside an egress.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Guarded {
    /// Each service written behind a fence, or held back for want of one.
    pub fenced: Vec<String>,
    /// The image of each service written inside another's network, whose program waits until
    /// that network is closed, with each path something is mounted at in any of them.
    pub inside: BTreeMap<String, BTreeSet<String>>,
    /// The image of each VPN guard that reads its last rules from a file.
    pub lasting: Vec<String>,
    /// Each service declaring egress.
    pub egressed: Vec<String>,
}

/// What the project `manifest`'s services and `installed`'s, wired as `chosen` settles
/// them with the operator's settings as `setting` answers, and with the pass service among
/// them where `pass`, writes behind a fence or beside an egress.
#[must_use]
pub fn guarded(
    manifest: &Manifest,
    installed: &[Installed],
    chosen: &Chosen,
    pass: bool,
    setting: &dyn Fn(&str) -> Option<String>,
) -> Guarded {
    let inputs = super::inputs::read(manifest, installed, chosen, pass, setting);
    let topology = inputs.topology();
    let reading = Reading {
        setting,
        ..Reading::bare()
    };
    let mut inside: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut lasting = BTreeSet::new();
    for unit in super::every_unit(manifest, installed, &inputs, &topology, &reading) {
        if matches!(topology.placed.get(unit.id), Some(Placed::Inside(_))) {
            inside
                .entry(unit.image.clone())
                .or_default()
                .extend(mounted_at(&unit));
        }
        if unit.last_rules.is_some() {
            lasting.insert(unit.image);
        }
    }
    Guarded {
        inside,
        lasting: lasting.into_iter().collect(),
        fenced: inputs
            .fenced
            .iter()
            .map(|fenced| fenced.service.clone())
            .collect(),
        egressed: inputs
            .egressed
            .iter()
            .map(|egressed| egressed.service.clone())
            .collect(),
    }
}
