//! What each service here says it rebuilds, which a copy leaves out.

use std::path::{Path, PathBuf};

use lemonfiber_manifest::container::{beneath, is_source, Mount};

use crate::app::Ctx;

/// A service here, with what its manifest says it rebuilds.
pub(super) struct Known {
    /// The service.
    pub(super) service: String,
    /// Each path beneath its configuration directory.
    rebuilt: Vec<String>,
    /// Each path beneath its mount tree.
    mounted: Vec<String>,
}

impl Known {
    /// `service`, which rebuilds `paths` and whose own mounts are `mounts`.
    fn of(service: String, paths: Vec<String>, mounts: &[Mount]) -> Self {
        let (mounted, rebuilt) = paths
            .into_iter()
            .partition(|path| beneath(mounts, path).is_some());
        Self {
            service,
            rebuilt,
            mounted,
        }
    }
}

/// Every path beneath a service's configuration directory `known` says it rebuilds, as the
/// service and the path.
pub(super) fn rebuilt(known: &[Known]) -> Vec<(String, String)> {
    known
        .iter()
        .flat_map(|one| {
            let paths = one.rebuilt.iter();
            paths.map(|path| (one.service.clone(), path.clone()))
        })
        .collect()
}

/// Every path beneath the services' mount trees `known` says one rebuilds.
pub(super) fn mounted(known: &[Known]) -> Vec<PathBuf> {
    known
        .iter()
        .flat_map(|one| {
            let paths = one.mounted.iter().filter(|path| is_source(path));
            paths.map(|path| Path::new(&one.service).join(path))
        })
        .collect()
}

/// Each path `placed` says it rebuilds: none for a stream guard the
/// operator declared unmanaged, which nothing here would hand what it enforces again.
fn left_out(ctx: &Ctx, placed: &crate::plugin::Placed) -> Vec<String> {
    let theirs = crate::unmanaged::covers(&ctx.settings.unmanaged, &placed.service);
    if theirs && crate::app::restore::guards(placed) {
        return Vec::new();
    }
    placed.fields.rebuilt.clone()
}

/// Every service of the stack and of every installed plugin, with what its manifest says it
/// rebuilds.
pub(super) fn known(ctx: &Ctx) -> Vec<Known> {
    let stack: Vec<Known> = ctx
        .stack
        .checked_manifest(ctx.today())
        .map(|manifest| {
            manifest
                .services
                .into_iter()
                .map(|service| Known::of(service.id, service.rebuilt, &service.mount))
                .collect()
        })
        .unwrap_or_default();
    let installed: Vec<Known> = crate::app::plugins::read(ctx)
        .map(|register| {
            register
                .installed()
                .iter()
                .flat_map(|one| &one.services)
                .map(|placed| {
                    let paths = left_out(ctx, placed);
                    Known::of(placed.service.clone(), paths, &placed.fields.mount)
                })
                .collect()
        })
        .unwrap_or_default();
    stack.into_iter().chain(installed).collect()
}
