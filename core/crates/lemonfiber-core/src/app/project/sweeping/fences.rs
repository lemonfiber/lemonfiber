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
    let fences = images(ctx, lemonfiber_bundled::FENCE).await;
    named
        .into_iter()
        .filter(|container| fences.contains(&container.image_id))
        .map(|container| container.id.clone())
        .collect()
}

/// Each network of the project the container of a service `topology` holds behind a fence, or
/// of that fence, stands on, while the engine was last not shown to hold a fence's rules or
/// its host answered no address: what no change takes away from under a service it holds
/// back. None while a fence can be written, or where the engine will not say what it holds.
pub(in crate::app::project) async fn standing_unfenced(
    ctx: &Ctx,
    topology: &Topology,
) -> BTreeSet<String> {
    if super::super::nftables_held(ctx) && !super::super::host_addresses(ctx).is_empty() {
        return BTreeSet::new();
    }
    let behind = |service: &str| {
        topology.placed.contains_key(service)
            && topology
                .namespace(service)
                .unwrap_or(service)
                .ends_with(crate::fence::SUFFIX)
    };
    ctx.seams
        .engine
        .list(&ctx.settings.project)
        .await
        .unwrap_or_default()
        .into_iter()
        .filter(|container| behind(&container.service))
        .flat_map(|container| container.networks)
        .collect()
}

/// The engine's id for each image on this machine in the repository `of` is in.
pub(super) async fn images(ctx: &Ctx, of: Option<&str>) -> BTreeSet<String> {
    let repository = of.map(crate::fence::repository);
    let held = ctx.seams.images.images().await.unwrap_or_default();
    let mut ids = BTreeSet::new();
    for tag in held
        .iter()
        .flat_map(|image| &image.tags)
        .filter(|tag| Some(crate::fence::repository(tag)) == repository)
    {
        if let Ok(Some(id)) = ctx.seams.images.identified(tag).await {
            ids.insert(id);
        }
    }
    ids
}
