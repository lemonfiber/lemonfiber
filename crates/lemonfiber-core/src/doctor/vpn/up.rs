//! What the egress guard answered asked whether its tunnel is up, and what the check
//! and the panel say of it.
//!
//! Asked over `network.egress-guard` before any address is compared: a tunnel the guard
//! says carries nothing has no exit to compare, and a guard that could not be asked
//! leaves the comparison to stand on its own, which is said rather than left silent.

use super::findings::finding;
use crate::doctor::{Finding, Verdict};
use crate::error::codes::vpn::TUNNEL_DOWN;
use crate::error::{Problem, Remedy, State};

/// The check a guard's answer to `up` is reported under.
pub const CHECK: &str = "vpn.tunnel-up";

/// The service holding the tunnel, as the stack names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guard {
    /// The id its container runs under.
    pub id: String,
    /// What the stack calls it in front of an operator.
    pub name: String,
}

/// What the egress guard answered asked whether its tunnel is up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Up {
    /// Its tunnel is up.
    Up,
    /// Its tunnel is down, by its own answer.
    Down(Guard),
    /// It could not be asked, or answered outside its contract: why, in the operator's
    /// words.
    Unasked(String),
}

impl Guard {
    /// What the guard answering `false` is called.
    #[must_use]
    pub fn reports_down(&self) -> String {
        format!("{} reports its tunnel down", self.name)
    }
}

/// What not being able to ask the guard is called, after `why`.
#[must_use]
pub fn could_not_be_asked(why: &str) -> String {
    format!("the egress guard could not be asked whether its tunnel is up: {why}")
}

/// The finding for a guard that answered its tunnel is down: a failure naming it, the
/// only finding the check makes, since no address was compared.
pub(super) fn down(guard: &Guard) -> Finding {
    finding(
        CHECK,
        &format!("{} tunnel", guard.name),
        Verdict::Fail(
            Problem::new(
                TUNNEL_DOWN,
                guard.reports_down(),
                "It answered over its contract that its tunnel carries no traffic, so \
                 nothing routes through it and torrents cannot transfer. No address was \
                 compared: a tunnel carrying nothing has no exit to compare against.",
                Remedy::new("Check the VPN's endpoint and credentials, then read its logs")
                    .with_detail(format!("lemonfiber logs {}", crate::shell::word(&guard.id))),
            )
            .in_state(State::Guided),
        ),
    )
    .about(&guard.id)
}

/// The finding for a guard that could not be asked, beside the comparison made without
/// its answer.
pub(super) fn unasked(why: &str) -> Finding {
    finding(
        CHECK,
        "The egress guard answers whether its tunnel is up",
        Verdict::Unverified {
            reason: could_not_be_asked(why),
            remedy: Remedy::new("Confirm the egress guard is running, then run this again"),
        },
    )
}
