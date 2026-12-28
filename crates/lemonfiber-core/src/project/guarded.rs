//! What the project writes behind a fence or beside an egress, read from the very inputs it
//! is written from, so what the engine is asked before a start and what the start writes
//! are one answer.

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
    let stacked = super::written(manifest, installed)
        .map(|service| (service.id.as_str(), service.reference()));
    let placed = installed
        .iter()
        .flat_map(|one| &one.services)
        .map(|placed| {
            let image = crate::plugin::program::pinned(placed);
            (placed.service.as_str(), image)
        });
    let mut inside: Vec<String> = stacked
        .chain(placed)
        .filter(|(id, _)| matches!(topology.placed.get(*id), Some(Placed::Inside(_))))
        .map(|(_, image)| image)
        .collect();
    inside.sort();
    inside.dedup();
    Guarded {
        inside,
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
