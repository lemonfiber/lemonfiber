//! The mount point the data location was on at the last good start, and whether it still is.
//!
//! A drive that goes may leave its mount point behind as an ordinary directory, and what the
//! location then names is there and is not the drive. Where it is mounted is told by the
//! volumes above it: the highest directory on the same volume as the location is where that
//! volume is mounted, whatever kind of volume it is.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::config::paths::Paths;
use crate::ports::filesystem::{Presence, Volume};

use super::super::super::{record, targets, Ctx};

/// How long finding a mount point may take before it is taken for unknown.
pub(crate) const WITHIN: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Kept {
    location: PathBuf,
    point: PathBuf,
}

impl Kept {
    /// Whether `location`, on a volume mounted at `now`, lost the mount kept for it: that lies
    /// beneath where it is now.
    fn lost(&self, location: &Path, now: &Path) -> bool {
        self.location == location && self.point != now && self.point.starts_with(now)
    }
}

/// A data location that is there on another mount than it was at the last good start.
pub(super) struct Strayed {
    pub(super) was: PathBuf,
    pub(super) now: PathBuf,
}

/// Where the volume `location` is on is mounted, or nothing where that cannot be told.
async fn point(volume: &dyn Volume, location: &Path) -> Option<PathBuf> {
    let Presence::On(on) = volume.presence(location).await else {
        return None;
    };
    let mut point = location;
    for above in location.ancestors().skip(1) {
        match volume.presence(above).await {
            Presence::On(other) if other == on => point = above,
            Presence::On(_) => break,
            Presence::Gone | Presence::Unknown => return None,
        }
    }
    Some(point.to_path_buf())
}

/// [`point`] of `location`, where it is told in time.
pub(crate) async fn found(ctx: &Ctx, location: &Path) -> Option<PathBuf> {
    let looking = point(ctx.seams.volume.as_ref(), location);
    tokio::time::timeout(WITHIN, looking).await.ok().flatten()
}

fn at(ctx: &Ctx) -> Option<PathBuf> {
    targets::layout(ctx).map(|paths| paths.data_mount())
}

/// Keep where `ctx`'s data location is mounted, after a start over it that came up. What was
/// kept stays where that cannot be told, and where the location lost that mount.
pub(crate) async fn kept(ctx: &Ctx) {
    let Some(location) = ctx.settings.data_root.as_deref() else {
        return;
    };
    let Some(point) = found(ctx, location).await else {
        return;
    };
    let before: Kept = record::kept(at(ctx).as_deref());
    if before.lost(location, &point) {
        return;
    }
    let kept = Kept {
        location: location.to_path_buf(),
        point,
    };
    let _ = record::keep(at(ctx).as_deref(), &kept);
}

/// Keep `before`, where `location` was mounted right before a start, where it is not there any
/// more or lost that mount since.
pub(crate) async fn kept_where_it_went(ctx: &Ctx, location: &Path, before: Option<&Path>) {
    let Some(before) = before else {
        return;
    };
    let held = Kept {
        location: location.to_path_buf(),
        point: before.to_path_buf(),
    };
    let looking = ctx.seams.volume.presence(location);
    let went = match tokio::time::timeout(WITHIN, looking).await {
        Ok(Presence::Gone) => true,
        Ok(Presence::On(_)) => {
            let now = found(ctx, location).await;
            now.is_some_and(|now| held.lost(location, &now))
        }
        Ok(Presence::Unknown) | Err(_) => false,
    };
    if went {
        let _ = record::keep(at(ctx).as_deref(), &held);
    }
}

/// Whether `location` lost the mount it was on: the volume it is on now is mounted above
/// where the one kept for it was. Nothing where none was kept for it or that cannot be told.
pub(super) async fn strayed(ctx: &Ctx, location: &Path) -> Option<Strayed> {
    let kept: Kept = record::kept(at(ctx).as_deref());
    if kept.location != location {
        return None;
    }
    let now = found(ctx, location).await?;
    kept.lost(location, &now).then_some(Strayed {
        was: kept.point,
        now,
    })
}

/// Forget where the data location was mounted, since it has been named again.
pub(crate) fn forgotten(paths: &Paths) {
    let _ = std::fs::remove_file(paths.data_mount());
}

#[cfg(test)]
mod tests;
