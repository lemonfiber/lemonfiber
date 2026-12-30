//! The checks of whose things are: who may read lemonfiber's own files, and who the engine and the
//! services run as.

use crate::app::Ctx;
use crate::doctor::Check;

/// Whether the files lemonfiber keeps credentials in, in the layout this machine resolved,
/// are readable only by their owner, and what the operator's overlay is merged over.
pub(super) fn own_files(ctx: &Ctx) -> [Box<dyn Check>; 2] {
    let guarded = crate::app::targets::layout(ctx)
        .as_ref()
        .map(crate::doctor::permissions::guarded)
        .unwrap_or_default();
    let permissions =
        crate::doctor::permissions::PermissionsCheck::new(ctx.seams.filesystem.clone(), guarded);
    [Box::new(permissions), Box::new(overlaid(ctx))]
}

/// Who the engine runs as, and who the services run as.
pub(super) fn run_as(ctx: &Ctx) -> [Box<dyn Check>; 2] {
    [
        Box::new(crate::doctor::rootless::RootlessCheck::new(
            ctx.seams.engine.clone(),
            &ctx.settings.docker,
        )),
        Box::new(crate::doctor::root_user::RootUserCheck::of(ctx)),
    ]
}

/// What the operator's overlay adds to the project written beside it.
fn overlaid(ctx: &Ctx) -> crate::doctor::overlay::OverlayCheck {
    crate::doctor::overlay::OverlayCheck::new(
        ctx.seams.filesystem.clone(),
        ctx.settings.env_file.clone(),
    )
    .beside(crate::app::project::directory(ctx))
}
