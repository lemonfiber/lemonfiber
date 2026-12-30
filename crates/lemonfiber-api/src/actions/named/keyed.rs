//! The actions a key may call, as the contract publishes them.

use lemonfiber_error::codes::{life, rate, update};
use lemonfiber_error::Code;

/// One action a key may call, as the contract publishes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ByAKey {
    /// The action, by the name every surface calls it.
    pub action: &'static str,
    /// Whether calling it disturbs the running system: services restart, or the tunnel
    /// is taken away to prove it comes back.
    pub disturbs: bool,
    /// Whether calling it again with the same arguments leaves the stack as calling it
    /// once did.
    ///
    /// Read by where the stack ends up, not by whether the work is done again: a second
    /// restart takes the services down a second time and leaves them running, as the
    /// first did. False where a second call can leave the stack somewhere the first did
    /// not: an update moves to whatever is newest by then, and a disturbing diagnosis
    /// takes the tunnel away each time to prove it comes back, so whether it does is the
    /// outcome of every call rather than of the first.
    pub idempotent: bool,
    /// The code a call carrying back an offer that has moved is refused with, where its
    /// rehearsal answers one; none where it answers no offer.
    pub moved: Option<Code>,
}

/// Every action a key may call, in the order they are worth reading.
///
/// Short on purpose, and every entry is something that can be undone or that widens
/// nothing the stack trusts. Held to [`crate::entitled::callable_by_a_key`], which is
/// what actually decides, by a test in both directions: a name here a key could not
/// call, or a command a key can call that no name here reaches, is red.
pub const KEY_CALLABLE: &[ByAKey] = &[
    ByAKey {
        action: "restart",
        disturbs: true,
        idempotent: true,
        moved: Some(life::RESTART_MOVED),
    },
    ByAKey {
        action: "diagnose",
        disturbs: true,
        idempotent: false,
        moved: None,
    },
    ByAKey {
        action: "update",
        disturbs: true,
        idempotent: false,
        moved: Some(update::UPDATE_MOVED),
    },
    ByAKey {
        action: "downloads-pause",
        disturbs: false,
        idempotent: true,
        moved: Some(rate::PAUSING_MOVED),
    },
    ByAKey {
        action: "downloads-resume",
        disturbs: false,
        idempotent: true,
        moved: Some(rate::PAUSING_MOVED),
    },
];

#[cfg(test)]
mod tests;
