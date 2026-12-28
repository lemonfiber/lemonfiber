//! What a plugin asks the operator to grant, and what of it waits.

use lemonfiber_manifest::Manifest;

use super::{approved, asked, crossed, reaching};
use crate::app::Ctx;
use crate::plugin::{Grant, Installed, Register};

/// Every service of a plugin of `installed` that reaches the core from behind its fence and is
/// not let to, by its plugin; and every credential a third-party plugin of `installed` asks
/// for, by a secret, an ask or a service filling what an operator's credential is handed for,
/// that no grant it holds covers, each with the plugin waiting for it: declined, never asked,
/// or of a service its asks came to reach after its install or that replaced the one its grant
/// was given for.
pub(crate) fn waiting(
    ctx: &Ctx,
    stack: &Manifest,
    installed: &[Installed],
) -> Vec<(String, Grant)> {
    let trusted = crate::plugin::first_party::TRUSTED;
    let closed = reaching::every(ctx, stack, installed)
        .into_iter()
        .filter(|one| !one.granted)
        .map(|one| (one.plugin, one.grant));
    installed
        .iter()
        .flat_map(|one| {
            crossed(ctx, stack, installed, one, trusted)
                .into_iter()
                .filter(|grant| !one.granted.iter().any(|held| held.alike(grant)))
                .map(|grant| (one.plugin.clone(), grant))
        })
        .chain(closed)
        .collect()
}

/// Every grant `would` asks for beside what `held` records, as approving it at `stamp` records
/// it.
pub(crate) fn asking(
    ctx: &Ctx,
    stack: &Manifest,
    held: &Register,
    would: &Installed,
    stamp: crate::instant::Instant,
) -> Vec<Grant> {
    let trusted = crate::plugin::first_party::TRUSTED;
    let asked = asked(ctx, stack, held.installed(), would, trusted);
    approved(&asked, Some(stamp))
}
