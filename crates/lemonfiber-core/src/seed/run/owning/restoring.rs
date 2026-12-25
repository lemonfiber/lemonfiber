//! What a restore forgets of who holds the parts whose state it puts back.

use std::path::PathBuf;

use super::carrying::resting_on;
use super::recording::UNDER;
use super::{Ctx, FIELD};
use crate::plugin::Installed;

/// Each service whose state a restore of the one service `restored` puts back: that
/// service and each of `installed` [`resting_on`] names; none where what is installed is
/// not known, which is every service.
pub(crate) fn resting(installed: Option<&[Installed]>, restored: &str) -> Option<Vec<String>> {
    installed.map(|installed| {
        installed
            .iter()
            .flat_map(|one| resting_on(one, restored))
            .chain([restored])
            .map(str::to_owned)
            .collect()
    })
}

/// The baseline a restore leaves once it forgets who holds the parts it puts back, ready
/// to be written where the next run reads it.
pub(crate) struct Forgetting {
    path: PathBuf,
    contents: String,
}

impl Forgetting {
    /// Write the baseline this forgetting leaves.
    ///
    /// # Errors
    ///
    /// Returns the store's failure where it could not be written.
    pub(crate) fn written(self) -> Result<(), crate::config::store::Failure> {
        crate::config::store::write(&self.path, &self.contents)
    }
}

/// The baseline is there but could not be read, so what it records cannot be forgotten.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Unread;

/// The baseline left once lemonfiber no longer records holding each of `services`, or
/// every service it records as its own where `services` is none; none where nothing
/// changes or the run is a rehearsal.
///
/// # Errors
///
/// Returns [`Unread`] where the baseline is there but could not be read.
pub(crate) fn unrestoring(
    ctx: &Ctx,
    services: Option<&[String]>,
) -> Result<Option<Forgetting>, Unread> {
    if ctx.dry_run {
        return Ok(None);
    }
    let (mut baseline, lost) = super::super::load_baseline(ctx).starting();
    if lost {
        return Err(Unread);
    }
    let services = services.map_or_else(|| baseline.recording(FIELD), <[String]>::to_vec);
    let mut changed = false;
    for service in &services {
        for field in [FIELD, UNDER] {
            changed |= baseline.expected(service, field).is_some();
            baseline.forget(service, field);
        }
    }
    let path = super::super::baseline::baseline_path(ctx);
    Ok(path.filter(|_| changed).map(|path| Forgetting {
        path,
        contents: serde_json::to_string(&baseline).unwrap_or_default(),
    }))
}

#[cfg(test)]
mod tests;
