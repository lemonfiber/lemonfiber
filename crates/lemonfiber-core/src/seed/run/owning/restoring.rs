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

/// Why what lemonfiber records of who holds a part could not be forgotten.
#[derive(Debug)]
pub(crate) enum Unforgotten {
    /// The baseline is there but could not be read.
    Unread,
    /// The baseline could not be written.
    Unwritten(crate::config::store::Failure),
}

/// A forgetting of who holds each of `services`, or every service lemonfiber records as
/// its own where `services` is none, in the baseline kept at `path`.
pub(crate) struct Forgetting {
    path: PathBuf,
    services: Option<Vec<String>>,
}

impl Forgetting {
    /// Forget, in the baseline as it is kept now, that lemonfiber holds each service this
    /// names, writing it only where that changes it.
    ///
    /// # Errors
    ///
    /// Returns why where the baseline could not be read or written.
    pub(crate) fn done(self) -> Result<(), Unforgotten> {
        let mut baseline = match super::super::baseline::loaded_at(&self.path) {
            super::super::Loaded::Fresh => return Ok(()),
            super::super::Loaded::Lost => return Err(Unforgotten::Unread),
            super::super::Loaded::Formed(baseline) => baseline,
        };
        let services = self.services.unwrap_or_else(|| baseline.recording(FIELD));
        let mut changed = false;
        for service in &services {
            for field in [FIELD, UNDER] {
                changed |= baseline.expected(service, field).is_some();
                baseline.forget(service, field);
            }
        }
        if !changed {
            return Ok(());
        }
        let contents = serde_json::to_string(&baseline).unwrap_or_default();
        crate::config::store::write(&self.path, &contents).map_err(Unforgotten::Unwritten)
    }
}

/// The forgetting a restore at `ctx` runs of who holds each of `services`, or of every
/// service where none; none where the run is a rehearsal or keeps no baseline.
///
/// # Errors
///
/// Returns [`Unforgotten::Unread`] where the baseline is there but could not be read.
pub(crate) fn unrestoring(
    ctx: &Ctx,
    services: Option<Vec<String>>,
) -> Result<Option<Forgetting>, Unforgotten> {
    if ctx.dry_run {
        return Ok(None);
    }
    if matches!(super::super::load_baseline(ctx), super::super::Loaded::Lost) {
        return Err(Unforgotten::Unread);
    }
    Ok(super::super::baseline::baseline_path(ctx).map(|path| Forgetting { path, services }))
}

#[cfg(test)]
mod tests;
