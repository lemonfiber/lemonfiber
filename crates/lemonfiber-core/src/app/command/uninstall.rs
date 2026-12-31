//! What one run was asked to take off this machine.
//!
//! One value rather than four fields on the dispatcher's table, for the reason the
//! hosting request beside it is one: what an operator is asking when they ask to
//! remove something is a single decision with parts, and spelling the parts out at
//! the routing table would put the longest arm in it on the request that must be
//! read most carefully.

use crate::app::Waiting;
use crate::uninstall::Tier;

/// What one run was asked to remove, and what it was answered with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Removing {
    /// Which of the four removals.
    pub tier: Tier,
    /// Whether the operator said to go ahead.
    ///
    /// On its own this is enough for the three tiers that leave the library alone.
    /// It is never enough for the one that does not — see [`Self::agreement`].
    pub confirm: bool,
    /// The name of the reading the operator agreed to, where they gave one.
    ///
    /// The tier that takes the library takes nothing without one: a bare yes could
    /// have been given against a disk that has since changed, and what it would
    /// destroy cannot be fetched again.
    pub agreement: Option<String>,
    /// Whether anything still coming down is let finish before the services stop.
    pub waiting: Waiting,
    /// Whether what a service keeps in volumes nobody named is left there.
    pub leaves_volumes: bool,
}

impl Removing {
    /// A reading, changing nothing — what a run that named a tier and no more asks
    /// for.
    #[must_use]
    pub fn surveying(tier: Tier) -> Self {
        Self {
            tier,
            confirm: false,
            agreement: None,
            waiting: Waiting::Never,
            leaves_volumes: false,
        }
    }

    /// The same request, gone ahead with.
    #[must_use]
    pub fn confirmed(mut self, confirm: bool) -> Self {
        self.confirm = confirm;
        self
    }

    /// The same request, answering a reading by the name it printed.
    #[must_use]
    pub fn agreeing(mut self, agreement: Option<String>) -> Self {
        self.agreement = agreement;
        self
    }

    /// The same request, letting what is coming down finish first.
    #[must_use]
    pub fn waiting(mut self, waiting: Waiting) -> Self {
        self.waiting = waiting;
        self
    }

    /// The same request, leaving what a service keeps in volumes nobody named there.
    #[must_use]
    pub const fn leaving_volumes(mut self, leaves_volumes: bool) -> Self {
        self.leaves_volumes = leaves_volumes;
        self
    }

    /// Whether this run may remove anything at all.
    ///
    /// A rehearsal is not an answer, which every other write in this product also
    /// holds; that half is the caller's, because a rehearsal still reports what a
    /// confirmed run would take.
    #[must_use]
    pub(crate) const fn goes_ahead(&self) -> bool {
        self.confirm
    }
}

#[cfg(test)]
mod tests;
