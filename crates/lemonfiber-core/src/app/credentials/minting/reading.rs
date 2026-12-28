//! Who reads a secret lemonfiber minted: asked before a replacement whether each could start
//! again on the new value, and each file that holds it written again after one.

use crate::app::Ctx;
use crate::plugin::{Holding, Installed};

/// Refuse to replace `installed`'s `secret` where one of `stopping`, or of what runs reading
/// it, mounts a data location that is not there: none could start again on the new value.
///
/// # Errors
///
/// Why the data location is not to be started over.
pub(super) async fn over(
    ctx: &Ctx,
    installed: &Installed,
    secret: &str,
    stopping: &[String],
) -> Result<(), String> {
    let setting = crate::settings::named(&installed.plugin, secret);
    let readers = readers(ctx, installed, &setting);
    let running = crate::settings::running(ctx, &readers).await;
    let starting = [stopping, running.as_ref().unwrap_or(&readers)].concat();
    crate::app::engine::grounded::would(ctx, &starting)
        .await
        .map_err(|refused| refused.summary)
}

/// Every service on this machine whose secrets file reads `setting` out of the secret store.
fn readers(ctx: &Ctx, installed: &Installed, setting: &str) -> Vec<String> {
    let (beside, resolved) = resolving(ctx, installed);
    crate::settings::run::read_by(ctx, &Holding::Store(setting.to_owned()), &beside, &resolved)
}

/// Every plugin installed, `installed` as it is given, and what the settings resolve to
/// beside them.
fn resolving(ctx: &Ctx, installed: &Installed) -> (Vec<Installed>, crate::settings::Resolved) {
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok();
    let beside: Vec<Installed> = crate::app::plugins::read(ctx)
        .map(|register| register.installed().to_vec())
        .unwrap_or_default()
        .into_iter()
        .filter(|one| one.plugin != installed.plugin)
        .chain(std::iter::once(installed.clone()))
        .collect();
    let resolved = crate::settings::Resolved::of(ctx, manifest.as_ref(), &beside);
    (beside, resolved)
}

/// Every secrets file on this machine reading `setting` out of the secret store, written
/// again with what it holds now: the services they are of, and why they could not be
/// written where they could not.
pub(super) fn read_anew(
    ctx: &Ctx,
    installed: &Installed,
    setting: &str,
) -> (Vec<String>, Option<String>) {
    let (beside, resolved) = resolving(ctx, installed);
    crate::settings::run::reread_by(ctx, &Holding::Store(setting.to_owned()), &beside, &resolved)
}
