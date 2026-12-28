//! How long the version an update took off is kept.

use crate::app::{record, Ctx};
use crate::journal::Kind;

use super::{Aside, ABOUT, COMING};

/// Whether `aside` is kept no longer: past the days the operator recorded, or, where they
/// recorded none, once the change record no longer holds its update. One whose record cannot
/// be read is kept.
fn is_over(ctx: &Ctx, aside: &Aside) -> bool {
    if let Some(days) = crate::settings::plugin_undo_days(ctx) {
        let kept = u64::from(days).saturating_mul(crate::instant::DAY);
        return ctx.stamp().since(aside.stamp) >= kept;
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
    let kept = super::root(ctx)
        .and_then(|root| std::fs::read_dir(root).ok())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|one| !one.file_name().to_string_lossy().ends_with(COMING));
    for one in kept {
        let about: Option<Aside> = record::kept(Some(&one.path().join(ABOUT)));
        if about.is_some_and(|aside| is_over(ctx, &aside)) {
            let _ = std::fs::remove_dir_all(one.path());
        }
    }
}
