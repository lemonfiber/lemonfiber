//! The disk setup's data location is on, which its plan is agreed to knowing.

use std::path::Path;

use super::proving::nearest_existing;
use crate::app::Ctx;
use crate::model::DataDisk;
use crate::ports::filesystem::{FileSystem, StorageFacts};
use crate::wizard::{Step, Wizard};

/// The disk the data location is on, where it was `given` just now or the walk is at the
/// review.
pub(super) async fn told(ctx: &Ctx, wizard: &Wizard, given: bool) -> Option<DataDisk> {
    let chosen = wizard.answers().data_location.as_deref()?;
    if given || wizard.at() == Step::Review {
        Some(located(ctx.seams.filesystem.as_ref(), chosen).await)
    } else {
        None
    }
}

/// The disk `chosen` is on, read from its nearest parent that exists.
async fn located(filesystem: &dyn FileSystem, chosen: &Path) -> DataDisk {
    let facts = match nearest_existing(filesystem, chosen).await {
        Some((base, _)) => filesystem.describe(&base).await,
        None => StorageFacts::unknown(),
    };
    let read = facts.total > 0;
    DataDisk {
        location: chosen.display().to_string(),
        mounted_at: read.then(|| facts.point.display().to_string()),
        system: read && facts.point == filesystem.system_disk(),
        available: read.then_some(facts.available),
    }
}

#[cfg(test)]
mod tests;
