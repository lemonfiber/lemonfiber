//! What a survey of the stack reads beside its manifest, as what is installed settles it.

use lemonfiber_manifest::Manifest;

use super::super::Ctx;
use crate::model::Waiting;
use crate::plugin::{Beside, Installed};

/// What a survey of the stack `manifest` declares reads beside it, as what is installed, the
/// operator's choices and what is recorded settle it now.
pub(crate) fn read_beside(ctx: &Ctx, manifest: &Manifest) -> Beside {
    let register = super::read_or_empty(ctx);
    let waiting = crate::settings::run::waiting(ctx, manifest, register.installed());
    beside_waiting(ctx, manifest, register.installed(), &waiting)
}

/// [`read_beside`], where what is `installed` and what is `waiting` are read already.
pub(crate) fn beside_waiting(
    ctx: &Ctx,
    manifest: &Manifest,
    installed: &[Installed],
    waiting: &[Waiting],
) -> Beside {
    let chosen = super::super::targets::chosen_fillers(ctx);
    Beside {
        services: crate::plugin::profiled(installed),
        replaced: crate::wiring::replaced(manifest, installed, &chosen)
            .into_iter()
            .collect(),
        waiting: waiting.iter().map(|one| one.service.clone()).collect(),
    }
}
