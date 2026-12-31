//! What reading and recording a plugin's own source comes to on a rehearsal.

use super::{authoring, cannot, reads, Asked, A_RECORDING_IS_THE_RUN};

/// What reading a plugin's own source reads and writes: recording writes what it takes,
/// unless it is holding what it takes to what is there.
pub(super) const fn authored(asked: &authoring::Asked) -> Asked {
    match asked {
        authoring::Asked::Claims { .. } => reads("plugin claims"),
        authoring::Asked::Published(authoring::Document::Schema) => reads("plugin schema"),
        authoring::Asked::Published(authoring::Document::Points) => {
            reads("plugin extension-points")
        }
        authoring::Asked::Published(authoring::Document::Vocabulary) => {
            reads("plugin capabilities")
        }
        authoring::Asked::Conform { .. } => reads("plugin conform"),
        authoring::Asked::Provenance { .. } => reads("plugin provenance"),
        authoring::Asked::Record { taking, .. } if taking.check => reads("plugin record --check"),
        authoring::Asked::Record { .. } => cannot("plugin record", A_RECORDING_IS_THE_RUN),
    }
}
