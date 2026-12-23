//! Which of a household member's own acts a service carrying a mark stalls, by the core
//! capability it fills.

use lemonfiber_contract::capabilities::{identity, media, request, stream};
use serde::Serialize;

use crate::plugin::Installed;

/// One of a household member's own acts a service the stack runs can stall.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[schemars(rename = "MemberAct")]
pub enum Act {
    /// Playing what the house holds.
    Play,
    /// Asking for something.
    Ask,
    /// Watching live TV.
    LiveTv,
    /// Signing in.
    SignIn,
}

/// Each act, with every core capability it needs filled.
const NEEDS: [(Act, &[&str]); 4] = [
    (
        Act::Play,
        &[media::serve::CAPABILITY, stream::guard::CAPABILITY],
    ),
    (
        Act::Ask,
        &[request::intake::CAPABILITY, request::gate::CAPABILITY],
    ),
    (
        Act::LiveTv,
        &[media::serve::CAPABILITY, stream::guard::CAPABILITY],
    ),
    (Act::SignIn, &[identity::source::CAPABILITY]),
];

/// Each act a capability filled by a service carrying a mark among `installed` stalls.
#[must_use]
pub fn stalled(installed: &[Installed]) -> Vec<Act> {
    let filled = crate::plugin::stalled(installed);
    NEEDS
        .iter()
        .filter(|(_, needs)| {
            needs
                .iter()
                .any(|need| filled.iter().any(|one| one == need))
        })
        .map(|(act, _)| *act)
        .collect()
}

#[cfg(test)]
mod tests;
