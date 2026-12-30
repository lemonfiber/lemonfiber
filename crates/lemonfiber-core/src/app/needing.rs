//! Which operation a command asks that its contract gained after its first minor, and
//! whether the service asked for it declares a minor reaching it.
//!
//! A service names the minor of each contract it answers, minor `0` where it names none.
//! A command asking an operation newer than that is offered where the service declares
//! it and nowhere else; one asked anyway is still asked, and answered `unsupported` by a
//! service that cannot do it.

use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_contract::capabilities::release::announce;

use super::{AnnounceAction, Automating, Command, Ctx, Viewing};
use crate::wiring::Fillers;

/// An operation of a contract a command asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Needed {
    /// The capability whose contract holds it.
    pub capability: &'static str,
    /// The contract's major.
    pub major: u32,
    /// The operation.
    pub operation: &'static str,
}

/// Letting a device in by the code it shows.
const APPROVING: Needed = Needed {
    capability: serve::CAPABILITY,
    major: serve::MAJOR,
    operation: "approve_code",
};

/// Holding the announce filters lemonfiber keeps.
pub(crate) const MAKING_FILTERS: Needed = Needed {
    capability: announce::CAPABILITY,
    major: announce::MAJOR,
    operation: "use_filters",
};

/// Every operation some command asks that its contract gained after its first minor.
pub const NEEDED: [Needed; 2] = [APPROVING, MAKING_FILTERS];

impl Needed {
    /// How a standing names it: `capability@major/operation`.
    #[must_use]
    pub fn named(&self) -> String {
        format!(
            "{}/{}",
            lemonfiber_contract::spoken(self.capability, self.major),
            self.operation
        )
    }

    /// The minor its contract gained it at in this build; none where this build's
    /// contract holds no such operation.
    #[must_use]
    pub fn since(&self) -> Option<u32> {
        lemonfiber_contract::capabilities::all()
            .into_iter()
            .find(|one| one.name == self.capability && one.major == self.major)?
            .operations
            .iter()
            .find(|operation| operation.name == self.operation)
            .map(|operation| operation.since)
    }

    /// Whether a service declaring `minor` for its contract reaches it.
    pub(crate) fn reached_at(&self, minor: Option<u32>) -> bool {
        matches!((minor, self.since()), (Some(minor), Some(since)) if minor >= since)
    }
}

impl Command {
    /// The operation this command asks that its contract gained after its first minor.
    #[must_use]
    pub const fn needed_operation(&self) -> Option<Needed> {
        match self {
            Command::Viewing(Viewing::ApproveDevice { .. }) => Some(APPROVING),
            Command::Automations(Automating::Announce(AnnounceAction::Filter(_))) => {
                Some(MAKING_FILTERS)
            }
            _ => None,
        }
    }
}

/// Each operation some command asks that the service asked for it on `ctx`'s machine
/// declares a minor reaching, as [`Needed::named`] names it.
pub(crate) fn reached(ctx: &Ctx) -> Vec<String> {
    let Ok(manifest) = ctx.stack.checked_manifest(ctx.today()) else {
        return Vec::new();
    };
    reached_by(&crate::app::targets::fillers_here(ctx, &manifest))
}

/// Each operation some command asks that the service `fillers` asks for it declares a
/// minor reaching.
fn reached_by(fillers: &Fillers) -> Vec<String> {
    NEEDED
        .iter()
        .filter(|needed| {
            needed.reached_at(crate::app::targets::declared(
                fillers,
                needed.capability,
                needed.major,
            ))
        })
        .map(Needed::named)
        .collect()
}

#[cfg(test)]
mod tests;
