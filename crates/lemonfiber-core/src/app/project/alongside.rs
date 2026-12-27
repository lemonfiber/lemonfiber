//! What starting, stopping or removing a service takes beside it: the profiles of the
//! services it runs inside, and the egress and the fence written for it.

use std::collections::BTreeSet;

use lemonfiber_manifest::Manifest;

use super::super::Ctx;
use super::{current, placed_on};
use crate::plugin::Installed;
use crate::project::Project;

/// The profiles of the services `services` run inside, which Compose has to activate for
/// them to start.
pub(crate) fn hosting(
    manifest: &Manifest,
    installed: &[Installed],
    project: &Project,
    services: &[String],
) -> BTreeSet<String> {
    crate::project::hosting(manifest, installed, &project.topology, services)
}

/// What starting or removing `installed`'s services addresses beside them, with everything
/// else installed here.
#[derive(Debug, Default)]
pub(crate) struct Alongside {
    /// The profiles of the services they run inside, which have to be active as well as
    /// their own.
    pub(crate) profiles: BTreeSet<String>,
    /// The egress written beside each of them declaring egress, by its id.
    pub(crate) egresses: Vec<String>,
    /// The fence written beside each of them running behind one, by its id.
    pub(crate) fences: Vec<String>,
}

/// What starting or removing `installed`'s services addresses beside them, as the project
/// this machine writes with `installed` among what is installed here. Nothing where the
/// stack or the register cannot be read.
pub(crate) fn alongside(ctx: &Ctx, installed: &Installed) -> Alongside {
    let services: Vec<String> = installed
        .services
        .iter()
        .map(|placed| placed.service.clone())
        .collect();
    ctx.stack
        .checked_manifest(ctx.today())
        .ok()
        .zip(super::super::plugins::read(ctx).ok())
        .map(|(manifest, register)| {
            let beside = super::super::plugins::beside(&register, installed);
            let project = current(ctx, &manifest, &beside);
            Alongside {
                profiles: hosting(&manifest, &beside, &project, &services),
                egresses: project.egresses_of(&services),
                fences: project.fences_of(&services),
            }
        })
        .unwrap_or_default()
}

/// The id of the fence `service` runs behind where it runs behind one: nothing where a
/// service of the stack or of a plugin installed here holds that id itself, or where the
/// stack or the register cannot be read to say so.
pub(crate) fn fence_beside(ctx: &Ctx, service: &str) -> Option<String> {
    let fence = crate::fence::of(service);
    let manifest = ctx.stack.manifest().ok()?;
    let register = super::super::plugins::read(ctx).ok()?;
    let held = manifest.services.iter().any(|one| one.id == fence)
        || register
            .installed()
            .iter()
            .flat_map(|one| &one.services)
            .any(|placed| placed.service == fence);
    (!held).then_some(fence)
}

/// The profiles starting or stopping `service` on its own has to activate: its own, and
/// that of each service a service under one of them runs inside, beside everything
/// installed here. Nothing where the stack or the register cannot be read.
pub(crate) fn activating(ctx: &Ctx, service: &str) -> BTreeSet<String> {
    ctx.stack
        .checked_manifest(ctx.today())
        .ok()
        .zip(super::super::plugins::read(ctx).ok())
        .map(|(manifest, register)| {
            let installed = register.installed();
            let topology = placed_on(ctx, &manifest, installed);
            let own = crate::project::profile_of(&manifest, installed, service)
                .into_iter()
                .collect();
            crate::project::closed(&manifest, installed, &topology, own)
        })
        .unwrap_or_default()
}
