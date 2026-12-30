//! Which operation a command asks that its contract gained after its first minor, and
//! whether the service asked for it offers it.
//!
//! A command asking such an operation is shown where the service states that it offers it and
//! nowhere else; one asked anyway is still asked, and answered `unsupported` by a service that
//! cannot do it.

use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_contract::Named;

use super::{Command, Ctx, Viewing};
use crate::wiring::Fillers;

/// Letting a device in by the code it shows.
const APPROVING: Named = serve::approve_code::OPERATION;

/// Every operation some command asks that its contract gained after its first minor.
pub const NEEDED: [Named; 1] = [APPROVING];

impl Command {
    /// The operation this command asks that its contract gained after its first minor.
    #[must_use]
    pub const fn needed_operation(&self) -> Option<Named> {
        match self {
            Command::Viewing(Viewing::ApproveDevice { .. }) => Some(APPROVING),
            _ => None,
        }
    }
}

/// Each operation some command asks that the service asked for it on `ctx`'s machine offers,
/// as `capability@major/operation`.
pub(crate) fn reached(ctx: &Ctx) -> Vec<String> {
    let Ok(manifest) = ctx.stack.checked_manifest(ctx.today()) else {
        return Vec::new();
    };
    reached_by(&crate::app::targets::fillers_here(ctx, &manifest))
}

/// Each operation some command asks that the service `fillers` asks for it offers.
fn reached_by(fillers: &Fillers) -> Vec<String> {
    NEEDED
        .iter()
        .filter(|needed| crate::app::targets::offered(fillers, needed))
        .map(Named::to_string)
        .collect()
}

#[cfg(test)]
mod tests;
