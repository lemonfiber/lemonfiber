//! What a restore forgets of who holds the parts whose state it puts back.

use std::path::PathBuf;

use super::carrying::resting_on;
use super::recording::{record_unknown, ELSEWHERE};
use super::{Ctx, FIELD};
use crate::instant::Instant;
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

/// A forgetting at `at` of who holds each of `services`, or every service the baseline kept at
/// `path` says that of where `services` is none, each then to be asked again.
pub(crate) struct Forgetting {
    path: PathBuf,
    services: Option<Vec<String>>,
    at: Instant,
}

/// The baseline text a forgetting wrote over, and where.
#[derive(Debug)]
pub(crate) struct Replaced {
    path: PathBuf,
    text: String,
}

impl Replaced {
    /// Write the baseline back as it was before the forgetting.
    ///
    /// # Errors
    ///
    /// Returns why where it could not be written.
    pub(crate) fn undone(&self) -> Result<(), crate::config::store::Failure> {
        crate::config::store::write(&self.path, &self.text)
    }
}

impl Forgetting {
    /// Whether the baseline this forgets in can be written, by writing what it holds again.
    ///
    /// # Errors
    ///
    /// Why it could not be written.
    pub(crate) fn tried(&self) -> Result<(), crate::config::store::Failure> {
        let (_, Some(text)) = super::super::baseline::read_at(&self.path) else {
            return Ok(());
        };
        let _hold = super::super::baseline::held(&self.path)?;
        crate::config::store::write(&self.path, &text)
    }

    /// Forget, in the baseline as it is kept now, who holds each service this names, writing it
    /// only where that changes it, and say what it wrote over where it did.
    ///
    /// # Errors
    ///
    /// Returns why where the baseline could not be read or written.
    pub(crate) fn done(self) -> Result<Option<Replaced>, Unforgotten> {
        if matches!(
            super::super::baseline::read_at(&self.path).0,
            super::super::Loaded::Fresh
        ) {
            return Ok(None);
        }
        let _hold = super::super::baseline::held(&self.path).map_err(Unforgotten::Unwritten)?;
        let (super::super::Loaded::Formed(mut baseline), Some(text)) =
            super::super::baseline::read_at(&self.path)
        else {
            return Err(Unforgotten::Unread);
        };
        let mut services: Vec<String> = [FIELD, ELSEWHERE]
            .iter()
            .flat_map(|field| baseline.recording(field))
            .filter(|one| self.services.as_ref().is_none_or(|all| all.contains(one)))
            .collect();
        services.sort_unstable();
        services.dedup();
        for service in &services {
            record_unknown(&mut baseline, service, self.at);
        }
        if services.is_empty() {
            return Ok(None);
        }
        let contents = serde_json::to_string(&baseline).unwrap_or_default();
        crate::config::store::write(&self.path, &contents).map_err(Unforgotten::Unwritten)?;
        Ok(Some(Replaced {
            path: self.path,
            text,
        }))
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
    Ok(
        super::super::baseline::baseline_path(ctx).map(|path| Forgetting {
            path,
            services,
            at: ctx.stamp(),
        }),
    )
}

#[cfg(test)]
mod tests;
