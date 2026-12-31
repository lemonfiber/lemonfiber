//! The disks that are low, as `status` says them.

use lemonfiber_core::space::Volume;
use lemonfiber_words::bytes::humanize;

use super::Lines;
use lemonfiber_words::text::plain;

/// Each disk that is low: how much is left on it, and what its filling costs.
pub(super) fn low(volumes: &[Volume]) -> Lines {
    let mut lines = Lines::default();
    for volume in volumes {
        lines.put(format!(
            "low on space: {} left for {} at {} — as it fills, {}",
            volume
                .free
                .map_or_else(|| "an unread amount".to_owned(), humanize),
            volume.role.word(),
            plain(&volume.at),
            volume.role.costs()
        ));
    }
    lines
}

#[cfg(test)]
mod tests;
