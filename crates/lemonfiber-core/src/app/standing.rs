//! What the web API composes its routes and its answers from, read in one place.

use serde::Serialize;

use super::Ctx;

mod stalled;
mod unready;

pub use stalled::{stalled, Act};
pub use unready::{Awaiting, Unready};

/// What the web API composes its routes and its answers from.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct StackStanding {
    /// The stack's own identifier, the one pairing material carries; absent where this
    /// machine has nowhere to keep one.
    pub stack: Option<String>,
    /// Each setting a command is refused without that is off on this machine.
    pub switched_off: Vec<String>,
    /// Whether a way to be told is configured.
    pub told: bool,
    /// Whether a phone's push endpoint is waiting to be woken.
    pub waiting: bool,
    /// Whether a household member's browser may be woken.
    pub wakes_browsers: bool,
    /// Whether household members may mint keys for themselves.
    pub members_mint: bool,
    /// Each operation a command asks that its contract gained after its first minor and
    /// the service asked for it declares, as `capability@major/operation`.
    pub reaches: Vec<String>,
    /// The origin a browser plays a title from, which the page's policy allows, where
    /// the core knows one: built from the stack's front door, never from a request.
    pub plays_from: Option<crate::screening::Origin>,
    /// Each of a household member's own acts a service carrying a mark stalls, by the core
    /// capability it fills, until the mark is cleared.
    pub stalled: Vec<Act>,
    /// Each action this machine is not set up for, and why: read where the standing is
    /// asked for with it, and empty otherwise.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unready: Vec<Unready>,
}

/// What the web API composes its routes and its answers from, on the machine `ctx` runs.
pub(crate) fn standing(ctx: &Ctx) -> StackStanding {
    StackStanding {
        stack: crate::companion::identified(ctx),
        switched_off: super::switched::switched_off(ctx),
        told: crate::notify::fanning::any_configured(ctx),
        waiting: crate::push::run::any_waiting(ctx),
        wakes_browsers: crate::settings::browser_push(ctx),
        members_mint: crate::keys::run::members_may_mint(ctx),
        reaches: super::needing::reached(ctx),
        plays_from: crate::screening::plays_from(ctx),
        stalled: super::plugins::read(ctx)
            .map(|register| stalled(register.installed()))
            .unwrap_or_default(),
        unready: Vec::new(),
    }
}

/// [`standing`], with each action this machine is not set up for.
pub(crate) async fn weighed(ctx: &Ctx) -> StackStanding {
    StackStanding {
        unready: unready::unready(ctx).await,
        ..standing(ctx)
    }
}

#[cfg(test)]
mod tests;
