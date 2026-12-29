//! What the project writes behind a fence or beside an egress, read from the very inputs it
//! is written from, so what the engine is asked before a start and what the start writes
//! are one answer.

use std::collections::BTreeSet;

use lemonfiber_manifest::Manifest;

use crate::plugin::Installed;
use crate::topology::Placed;
use crate::wiring::Chosen;

/// The services a project writes behind a fence or beside an egress.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Guarded {
    /// Each service written behind a fence, or held back for want of one.
    pub fenced: Vec<String>,
    /// The image of each service written inside another's network, whose program waits until
    /// that network is closed.
    pub inside: Vec<String>,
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
    let stacked = super::written(manifest, installed).map(|service| {
        let reads = service.last_rules.is_some();
        (service.id.as_str(), service.reference(), reads)
    });
    let placed = installed
        .iter()
        .flat_map(|one| &one.services)
        .map(|placed| {
            let image = crate::plugin::program::pinned(placed);
            let reads = placed.fields.last_rules.is_some();
            (placed.service.as_str(), image, reads)
        });
    let mut inside = BTreeSet::new();
    let mut lasting = BTreeSet::new();
    for (id, image, reads) in stacked.chain(placed) {
        if matches!(topology.placed.get(id), Some(Placed::Inside(_))) {
            inside.insert(image.clone());
        }
        if reads {
            lasting.insert(image);
        }
    }
    Guarded {
        inside: inside.into_iter().collect(),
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
