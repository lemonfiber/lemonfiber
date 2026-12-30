//! The media server that signs the household in itself, where the one chosen does.

use crate::app::Ctx;
use crate::door::Facing;
use crate::model::SignsInItself;
use crate::wiring::{Apart, Fillers};

/// Whether the media server chosen signs the household in itself, and how that is said.
pub(crate) fn said(ctx: &Ctx, manifest: &lemonfiber_manifest::Manifest) -> Option<String> {
    let fillers = crate::app::targets::fillers_here(ctx, manifest);
    here(ctx, manifest, &fillers).map(|apart| format!("{}.", apart.said()))
}

/// The media server chosen and the one the accounts are in, where they are not the same
/// among `fillers`.
pub(crate) fn here<'f>(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    fillers: &'f Fillers,
) -> Option<Apart<'f>> {
    let register = crate::app::plugins::read_or_empty(ctx);
    let open = crate::door::open_library(&manifest.services, register.installed(), fillers);
    crate::wiring::apart(fillers, open.is_some())
}

/// Where people make their account, where the media server chosen signs them in itself.
pub(crate) async fn signs_in_itself(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
) -> Option<SignsInItself> {
    let said = said(ctx, manifest)?;
    let register = crate::app::plugins::read_or_empty(ctx);
    let fillers = crate::app::targets::fillers_here(ctx, manifest);
    let named = ctx.site.name().await;
    let place = crate::door::run::place(ctx, named.as_deref());
    let address = crate::door::candidates(&manifest.services, register.installed(), &fillers)
        .iter()
        .find(|candidate| candidate.facing == Some(Facing::Watching))
        .and_then(|candidate| crate::door::run::reached(candidate, &place))
        .map(|address| address.url);
    Some(SignsInItself { said, address })
}

#[cfg(test)]
mod tests;
