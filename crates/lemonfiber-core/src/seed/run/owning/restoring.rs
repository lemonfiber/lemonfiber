//! What a restore of one service's state forgets of who holds the parts that state
//! belongs to.

use super::carrying::resting_on;
use super::recording::UNDER;
use super::{Ctx, FIELD};
use crate::plugin::Installed;

/// Forget, in the baseline, that lemonfiber holds each part whose state a restore of the
/// one service `restored` puts back, where it is not a rehearsal and the baseline reads:
/// that service and each of `installed` [`resting_on`] names, or every service recorded
/// as lemonfiber's where what is installed is not known.
///
/// # Errors
///
/// Returns the store's failure where the baseline could not be written.
pub(crate) fn unrestored(
    ctx: &Ctx,
    installed: Option<&[Installed]>,
    restored: &str,
) -> Result<(), crate::config::store::Failure> {
    if ctx.dry_run {
        return Ok(());
    }
    let (mut baseline, lost) = super::super::load_baseline(ctx).starting();
    if lost {
        return Ok(());
    }
    let services: Vec<String> = match installed {
        Some(installed) => installed
            .iter()
            .flat_map(|one| resting_on(one, restored))
            .chain([restored])
            .map(str::to_owned)
            .collect(),
        None => baseline.recording(FIELD),
    };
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
    super::super::written_baseline(ctx, &baseline)
}

#[cfg(test)]
mod tests;
