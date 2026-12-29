//! What a service placed inside another's network starts with: the program that waits until
//! that network is closed to all but what its guard carries, ahead of its image's own start.

use super::{literal, Unit};

/// What a service inside another's network waits for, and what it then starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Awaits {
    /// The port the service holding that network answers on there, where it answers on one.
    pub port: Option<u16>,
    /// Whether that service ends by refusing the engine's own resolver.
    pub lasting: bool,
    /// How its own image starts.
    pub start: crate::ports::docker::Start,
}

/// What `unit` starts with where it waits for its network: the waiting program, the port it
/// asks first, whether the engine's own resolver is to be refused, and its image's own
/// entrypoint.
pub(super) fn entrypoint(unit: &Unit<'_>) -> Vec<String> {
    let Some(awaits) = &unit.awaits else {
        return Vec::new();
    };
    let port = awaits.port.map_or_else(
        || crate::fence::PORTLESS.to_owned(),
        |port| port.to_string(),
    );
    [
        crate::fence::WAITING.to_owned(),
        crate::fence::WAIT.to_owned(),
        port,
        if awaits.lasting {
            crate::fence::LASTING
        } else {
            crate::fence::UNLASTING
        }
        .to_owned(),
    ]
    .into_iter()
    .chain(awaits.start.entrypoint.iter().map(|word| literal(word)))
    .collect()
}

/// The arguments `unit` starts with: its own, and where it has none and something is written
/// ahead of its image's entrypoint, which has Compose drop them, the image's.
pub(super) fn command<'u>(unit: &'u Unit<'_>) -> &'u [String] {
    match &unit.awaits {
        Some(awaits) if unit.command.is_empty() => &awaits.start.command,
        _ => &unit.command,
    }
}
