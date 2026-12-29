//! What a run of a wiring command reads and writes, and what one of the operator's own media
//! server does.

use super::{reads, reports, Asked};
use crate::app::{Linking, Owning};
use crate::model::kind;

/// What `linking` reads or writes.
pub(super) const fn linked(linking: &Linking) -> Asked {
    match linking {
        Linking::Read => reads("wiring"),
        Linking::Fill(_) => reports("wiring fill", &[kind::SUBSTITUTION]),
        Linking::Own(Owning::Read) => reads("media-server"),
        Linking::Own(_) => reports("media-server", &[kind::CONNECTION]),
    }
}
