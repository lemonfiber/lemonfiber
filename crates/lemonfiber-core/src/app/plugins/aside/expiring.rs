//! How long the version an update took off is kept.

use std::path::Path;

use crate::app::{Ctx, record};
use crate::journal::Kind;

use super::{ABOUT, Aside};
use crate::plugin::Installed;

/// Whether `aside` is kept no longer: past the days the operator recorded, or once the change
/// record does not hold its update, which nothing can undo from then on, a record a restore
/// brought back among them. Where that record cannot be read, only the days count.
pub(super) fn is_over(ctx: &Ctx, aside: &Aside) -> bool {
    let past = |days: u32| {
        let kept = u64::from(days).saturating_mul(crate::instant::DAY);
        ctx.stamp().since(aside.stamp) >= kept
    };
    if crate::settings::plugin_undo_days(ctx).is_some_and(past) {
        return true;
    }
    let names = |change: &crate::journal::Change| {
        change.at == aside.stamp
            && change.target == aside.was.plugin
            && matches!(change.kind, Kind::Updated { .. })
    };
    crate::app::targets::layout(ctx)
        .and_then(|paths| crate::app::recover::journal_at(&paths.journal()).ok())
        .is_some_and(|journal| !journal.changes().iter().any(names))
}

/// Take away each version kept that is kept no longer.
pub(crate) fn swept(ctx: &Ctx) {
    for one in super::returning::every(ctx) {
        let about: Option<Aside> = record::kept(Some(&one.join(ABOUT)));
        if about.is_some_and(|aside| is_over(ctx, &aside)) {
            gone(ctx, &one, None);
        }
    }
}

/// Forget each secret made for the version kept at `at` that neither the version installed nor
/// `still`, one kept on, declares, since nothing reads it any more, and take that version
/// away. Where one could not be forgotten and nothing takes its place, it stays, for the next
/// sweep to try again.
pub(super) fn gone(ctx: &Ctx, at: &Path, still: Option<&Installed>) {
    let about: Option<Aside> = record::kept(Some(&at.join(ABOUT)));
    let forgotten = about.is_none_or(|aside| forgotten(ctx, &aside.was, still));
    if forgotten || still.is_some() {
        let _ = std::fs::remove_dir_all(at);
    }
}

/// Whether each secret made for `was` that nothing else declares is out of the secret store.
fn forgotten(ctx: &Ctx, was: &Installed, still: Option<&Installed>) -> bool {
    let register = crate::app::plugins::read_or_empty(ctx);
    let read = |id: &str| {
        let mut declaring = register.holds(&was.plugin).into_iter().chain(still);
        declaring.any(|one| one.declared.secrets.iter().any(|secret| secret.id == id))
    };
    let operation = crate::plugin::owner(&was.plugin);
    was.declared
        .secrets
        .iter()
        .filter(|secret| secret.minted && !read(&secret.id))
        .map(|secret| crate::settings::named(&was.plugin, &secret.id))
        .map(|name| crate::app::targets::forget_named(ctx, name, &operation))
        .all(|one| one.is_ok())
}
