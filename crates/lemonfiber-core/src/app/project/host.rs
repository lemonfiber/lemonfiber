//! What the engine's host is asked before a project is written that holds a fenced
//! service, one declaring egress or one taking `render`: its addresses and the group
//! owning its render devices; and what this machine calls itself, for a service told the
//! addresses it answers at.

use lemonfiber_manifest::{Manifest, Service};

use super::super::Ctx;
use crate::listener::{Drawing, Served};
use crate::plugin::Installed;
use crate::project::Guarded;

/// Why each answer the engine's host was asked for was not kept, where it was not.
#[derive(Default)]
pub(crate) struct Asked {
    /// Why its addresses were not asked or kept for a fence or an egress.
    pub(crate) fencing: Option<String>,
    /// Why the group owning its render devices was not asked or kept.
    pub(crate) rendering: Option<String>,
    /// What serves the listener the stack's services reach the core at, for as long as this
    /// is held, or why nothing does; nothing where nothing needs it.
    pub(crate) listening: Option<Result<Served, String>>,
}

impl Asked {
    /// Hand what serves the listener to the act `ctx` carries out, which lets go of it as it
    /// ends.
    pub(crate) fn let_go(self, ctx: &Ctx) {
        ctx.act.hold(self.listening);
    }
}

/// Have the listener served before the project `manifest` and `installed` come to is written,
/// where a service in them reaches the core, so a fence written with it is open from its
/// first start, a port drawn as `drawing` says. A rehearsal has nothing served.
pub(crate) async fn listening(
    ctx: &Ctx,
    manifest: &Manifest,
    installed: &[Installed],
    drawing: Drawing,
) -> Option<Result<Served, String>> {
    if ctx.dry_run {
        return None;
    }
    Box::pin(crate::listener::readied(ctx, manifest, installed, drawing))
        .await
        .transpose()
}

/// Ask the engine's host what starting `stack`'s and `installed`'s services reads of it,
/// where `guarded` is what the project they are written into holds behind a fence or
/// beside an egress, and keep each answer where the project reads it.
pub(crate) async fn asked(
    ctx: &Ctx,
    stack: &[Service],
    installed: &[Installed],
    guarded: &Guarded,
) -> Asked {
    let image = lemonfiber_bundled::FENCE;
    super::naming::readied(ctx, stack, installed).await;
    Asked {
        fencing: Box::pin(super::fencing::readied(ctx, guarded, image))
            .await
            .or(Box::pin(super::programmed::readied(ctx, &guarded.inside, image)).await)
            .or(Box::pin(super::lasting::readied(ctx, &guarded.lasting)).await),
        rendering: Box::pin(super::rendering::readied(ctx, stack, installed, image)).await,
        listening: None,
    }
}
