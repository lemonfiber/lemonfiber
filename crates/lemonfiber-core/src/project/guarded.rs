//! What the project writes behind a fence or beside an egress, read from the very inputs it
//! is written from, so what the engine is asked before a start and what the start writes
//! are one answer.

use lemonfiber_manifest::Manifest;

use crate::plugin::Installed;
use crate::wiring::Chosen;

/// The services a project writes behind a fence or beside an egress.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Guarded {
    /// Each service written behind a fence, or held back for want of one.
    pub fenced: Vec<String>,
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
    Guarded {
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
