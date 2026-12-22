//! Which of a household member's own acts is not working right now because a service it
//! needs carries a mark, said in the household's words and never naming the service.

use std::collections::BTreeMap;

use lemonfiber_core::app::standing::Act;
use lemonfiber_error::codes::stack::SERVICE_MARKED;
use lemonfiber_error::household::Obstacle;
use serde::Serialize;

use super::{served_at, Standing};

/// One of a household member's own acts not working right now, and what they are told.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "StalledAct")]
pub struct Stalled {
    /// The act.
    pub act: Act,
    /// That it is not working right now and whoever runs the house has been told, with
    /// what the member can do, in the household's words.
    pub obstacle: Obstacle,
}

/// The action a member does `act` with, where one does: signing in is every member's.
const fn done_with(act: Act) -> Option<&'static str> {
    match act {
        Act::Play => Some("play"),
        Act::Ask => Some("ask"),
        Act::LiveTv => Some("tune"),
        Act::SignIn => None,
    }
}

/// Each of `acts` the member `capabilities` were answered to may do: one whose action this
/// stack has and does not refuse them.
pub(super) fn stalled(acts: &[Act], capabilities: &BTreeMap<String, Standing>) -> Vec<Stalled> {
    acts.iter()
        .filter(|act| {
            done_with(**act).is_none_or(|action| {
                capabilities
                    .get(&served_at(action))
                    .is_some_and(|standing| *standing != Standing::Unpermitted)
            })
        })
        .map(|act| Stalled {
            act: *act,
            obstacle: Obstacle::new(SERVICE_MARKED, String::new()).spoken(),
        })
        .collect()
}

#[cfg(test)]
mod tests;
