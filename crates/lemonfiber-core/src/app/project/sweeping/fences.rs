//! The containers of a fence whose service the project no longer places, which Compose cannot
//! take away once its file stops declaring them.

use std::collections::BTreeSet;

use crate::ports::docker::Container;
use crate::topology::Topology;

use super::super::super::Ctx;

/// The engine's identifier of each of `containers` of the project named as a fence that
/// neither `topology` places nor `theirs` names, where it runs an image in the repository
/// this build's fence is in. An engine that will not say what it holds names none.
pub(super) async fn of(
    ctx: &Ctx,
    containers: &[Container],
    topology: &Topology,
    theirs: &[String],
) -> Vec<String> {
    let named: Vec<&Container> = containers
        .iter()
        .filter(|container| {
            container.project == ctx.settings.project
                && container.service.ends_with(crate::fence::SUFFIX)
                && !topology.placed.contains_key(&container.service)
                && !theirs.contains(&container.service)
        })
        .collect();
    if named.is_empty() {
        return Vec::new();
    }
    let fences = images(ctx).await;
    named
        .into_iter()
        .filter(|container| fences.contains(&container.image_id))
        .map(|container| container.id.clone())
        .collect()
}

/// The engine's id for each image on this machine in the repository this build's fence is in.
async fn images(ctx: &Ctx) -> BTreeSet<String> {
    let Some(repository) = lemonfiber_bundled::FENCE.map(crate::fence::repository) else {
        return BTreeSet::new();
    };
    let held = ctx.seams.images.images().await.unwrap_or_default();
    let mut ids = BTreeSet::new();
    for tag in held
        .iter()
        .flat_map(|image| &image.tags)
        .filter(|tag| crate::fence::repository(tag) == repository)
    {
        if let Ok(Some(id)) = ctx.seams.images.identified(tag).await {
            ids.insert(id);
        }
    }
    ids
}
