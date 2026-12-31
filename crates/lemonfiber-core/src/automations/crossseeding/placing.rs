//! Whether the cross-seed tool's link directory and each root it searches share one
//! filesystem, read through the tool's own mounts and the storage survey.

use std::path::{Path, PathBuf};

use crate::app::Ctx;
use crate::ports::docker::Mounted;
use crate::ports::service::CrossSeedPaths;
use crate::wiring::Filler;

/// Why the link directory and a source root in `paths`, as `filler` sees them, cannot be
/// linked between: the first source root on another filesystem, or a path the survey cannot
/// place; nothing where every root shares the link directory's filesystem.
pub(super) async fn apart(ctx: &Ctx, filler: &Filler, paths: &CrossSeedPaths) -> Option<String> {
    let mounts = match mounts(ctx, filler).await {
        Ok(mounts) => mounts,
        Err(why) => return Some(why),
    };
    let link = &paths.link_directory;
    let linked = match placed(ctx, &mounts, link).await {
        Ok(point) => point,
        Err(why) => return Some(why),
    };
    for source in &paths.sources {
        match placed(ctx, &mounts, source).await {
            Ok(point) if point == linked => {}
            Ok(_) => {
                return Some(format!(
                    "the link directory {link} and the source root {source} are not on one \
                     filesystem"
                ))
            }
            Err(why) => return Some(why),
        }
    }
    None
}

/// What is mounted into `filler`'s container, or why it cannot be read.
pub(super) async fn mounts(ctx: &Ctx, filler: &Filler) -> Result<Vec<Mounted>, String> {
    let containers = ctx
        .seams
        .engine
        .list(&ctx.settings.project)
        .await
        .map_err(|failure| format!("its mounts could not be read: {failure}"))?;
    containers
        .into_iter()
        .find(|container| container.service == filler.id)
        .map(|container| container.mounts)
        .ok_or_else(|| {
            format!(
                "{} is not running, so its mounts could not be read",
                filler.id
            )
        })
}

/// The point the filesystem holding `path`, as the container sees it, is mounted at on this
/// machine, or why it cannot be placed.
async fn placed(ctx: &Ctx, mounts: &[Mounted], path: &str) -> Result<PathBuf, String> {
    let host = on_host(mounts, Path::new(path)).ok_or_else(|| {
        format!("{path} is on no mount, so it is on the container's own filesystem")
    })?;
    let point = ctx.storage().describe(&host).await.point;
    if point.as_os_str().is_empty() {
        return Err(format!(
            "the filesystem holding {path}, at {} here, could not be told",
            host.display()
        ));
    }
    Ok(point)
}

/// Where `path` inside the container is on this machine: beneath the deepest mount holding
/// it, and nothing where none does.
pub(super) fn on_host(mounts: &[Mounted], path: &Path) -> Option<PathBuf> {
    mounts
        .iter()
        .filter_map(|mount| {
            path.strip_prefix(&mount.destination).ok().map(|rest| {
                (
                    mount.destination.components().count(),
                    mount.source.join(rest),
                )
            })
        })
        .max_by_key(|(depth, _)| *depth)
        .map(|(_, host)| host)
}
