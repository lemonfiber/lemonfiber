//! An update that held, as the journal says it.

use crate::app::Ctx;
use crate::error::Problem;
use crate::journal::{Change, Kind};

use super::{Aside, nowhere};

/// Write to the journal that the update of `aside` replaced one version with the other, where
/// it does not say so yet: only once the record names the version that came on.
///
/// The versions are journalled as they are told apart, and the history says them so once
/// neither is on the machine. A line this update has already is known by its moment, whatever
/// words it holds.
///
/// # Errors
///
/// Where the journal has nowhere to go or cannot be written.
pub(in crate::app::plugins) fn journalled(ctx: &Ctx, aside: &Aside) -> Result<(), Box<Problem>> {
    let (previous, current) = aside.versions();
    let change = Change {
        at: aside.stamp,
        operation: crate::plugin::owner(&aside.was.plugin),
        target: aside.was.plugin.clone(),
        kind: Kind::Updated { previous, current },
    };
    let paths = crate::app::targets::layout(ctx).ok_or_else(nowhere)?;
    let journal = paths.journal();
    let held = crate::app::recover::journal_at(&journal)?;
    let is_said = held.changes().iter().any(|one| {
        (one.at, &one.target) == (change.at, &change.target)
            && matches!(one.kind, Kind::Updated { .. })
    });
    if !is_said {
        crate::app::recover::journalled(&journal, std::slice::from_ref(&change))?;
    }
    Ok(())
}
