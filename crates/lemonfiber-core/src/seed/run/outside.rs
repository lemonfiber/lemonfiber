//! The plugins asked nothing over a contract, since they answered outside it.
//!
//! What a run could not do through such a plugin reads as skipped where it would have been
//! done. This says why, once for each plugin and capability, with what lets it answer again.

use super::Ctx;
use crate::seed::{State, Wiring};

/// Each answer outside a contract kept against a plugin, one this run drew included.
pub(super) fn kept(ctx: &Ctx) -> Vec<Wiring> {
    crate::app::plugins::nonconforming(ctx)
        .iter()
        .map(|one| {
            Wiring::settled(
                format!("{} over {}", one.plugin, one.capability),
                State::Failed { detail: one.said() },
            )
        })
        .collect()
}

#[cfg(test)]
mod tests;
