//! An adapter that asks for what the service it stands in front of asks for.

use crate::wiring::{Filler, Fillers};

/// Whether the service `asker` stands in front of asks for `capability` itself. An adapter
/// that asks beside its upstream reaches what fills it, to look at what the upstream was
/// handed; the upstream is what is told about it, once.
pub(super) fn asked_behind(fillers: &Fillers, asker: &Filler, capability: &str) -> bool {
    fillers.fronted_by(asker).is_some_and(|upstream| {
        fillers
            .asks()
            .iter()
            .any(|ask| ask.by == upstream.id && ask.capability == capability)
    })
}
