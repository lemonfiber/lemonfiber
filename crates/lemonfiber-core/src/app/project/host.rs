//! What the engine's host is asked before a project is written that holds a fenced
//! service, one declaring egress or one taking `render`: its addresses and the group
//! owning its render devices.

use lemonfiber_manifest::{Manifest, Service};

use super::super::Ctx;
use crate::listener::Served;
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
    /// Let go of the listener, and say through the context's narrator where nothing answers
    /// the stack's services from then on, with the command that has it served.
    pub(crate) async fn let_go(self, ctx: &Ctx) {
        let why = match self.listening {
            None => None,
            Some(Err(why)) => Some(why),
            Some(Ok(served)) => crate::listener::outlasting(ctx, served).await.err(),
        };
        if let Some(why) = why {
            ctx.narrator.say(&why).await;
        }
    }
}

/// Have the listener served before the project `manifest` and `installed` come to is written,
/// where a service in them reaches the core, so a fence written with it is open from its
/// first start. A rehearsal has nothing served.
pub(crate) async fn listening(
    ctx: &Ctx,
    manifest: &Manifest,
    installed: &[Installed],
) -> Option<Result<Served, String>> {
    if ctx.dry_run {
        return None;
    }
    Box::pin(crate::listener::readied(ctx, manifest, installed))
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
    Asked {
        fencing: Box::pin(super::fencing::readied(ctx, guarded, image)).await,
        rendering: Box::pin(super::rendering::readied(ctx, stack, installed, image)).await,
        listening: None,
    }
}

#[cfg(test)]
mod tests;
