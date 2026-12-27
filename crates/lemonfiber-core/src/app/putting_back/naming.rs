//! The run a stamp names, read off the journal.

use crate::error::Problem;
use crate::instant::Instant;
use crate::journal::Change;

use super::refused::{more_than_one, no_such_run};

/// Whether `change` minted a secret nothing held before: putting it back leaves its plugin's
/// services no value to be written, as removing the plugin does.
pub(super) fn made(change: &Change) -> bool {
    matches!(
        &change.kind,
        crate::journal::Kind::Secret { from, previous: None, .. }
            if from == crate::settings::Source::Minted.as_str()
    )
}

/// The run stamped `at` that moved a guard onto its plugin, where one did: judged as that
/// run whatever else shares its stamp, so it is refused for good rather than as one of
/// several.
pub(super) fn moved_at(changes: &[Change], at: Instant) -> Option<String> {
    changes
        .iter()
        .find(|change| {
            change.at == at && matches!(change.kind, crate::journal::Kind::MovedInPlace { .. })
        })
        .map(|change| change.operation.clone())
}

/// The one operation a stamp names, refusing where it names none or several. What a start
/// journals of the project's own upkeep beside a run is not the run meant.
pub(super) fn operation_at(changes: &[Change], at: Instant) -> Result<String, Box<Problem>> {
    let mut named: Vec<&str> = changes
        .iter()
        .filter(|change| change.at == at)
        .map(|change| change.operation.as_str())
        .collect();
    named.sort_unstable();
    named.dedup();
    if named.len() > 1 {
        named.retain(|one| *one != crate::app::project::OPERATION);
    }
    match named.as_slice() {
        [] => Err(Box::new(no_such_run(&at.to_string()))),
        [one] => Ok((*one).to_owned()),
        several => Err(Box::new(more_than_one(&at.to_string(), several))),
    }
}
