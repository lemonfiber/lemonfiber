//! Putting the version an update replaced back on.

use std::path::Path;

use futures_util::future::OptionFuture;

use super::swapping::running::told;
use crate::instant::Instant;
use crate::plugin::{Installed, Restored, told_apart};

use super::super::super::Ctx;
use super::super::proving;
use super::super::writing::carry_out;

/// Put `was`, the version an update replaced with `would`, back on, from its record alone.
///
/// Its record is enough because it is what every write its install made was derived
/// from: the same record yields the same directories and the same document. Nothing is
/// started where the files would not land, since a container started without its
/// document is one Compose has no description of. A service it holds back beside `others`,
/// every plugin installed, waiting or owed a proof, is not started.
pub(in crate::app::plugins) async fn restored(
    ctx: &Ctx,
    (was, would, others): (&Installed, &Installed, &[Installed]),
    stack: &Path,
    stamp: Instant,
) -> Restored {
    let asked = super::super::planned::asked(ctx, was).await;
    let manifest = super::super::writing::stack_manifest(ctx).ok();
    let networked = OptionFuture::from(manifest.as_ref().map(|manifest| async move {
        super::super::planned::networked(ctx, manifest, was)
            .await
            .is_ok()
    }))
    .await
    .unwrap_or(false);
    let held = manifest.as_ref().map_or_else(Vec::new, |manifest| {
        super::owing::held(ctx, manifest, (was, others))
    });
    let startable = networked && super::super::planned::fenced(ctx, was, &asked).is_ok();
    asked.let_go(ctx);
    let handed = || {
        manifest
            .as_ref()
            .is_some_and(|manifest| crate::app::targets::handed_again(ctx, manifest, was).is_ok())
    };
    let placed = super::super::writing::unlinked(ctx, was, stack).is_ok()
        && handed()
        && super::super::planned::writes(ctx, was, stack, None)
            .and_then(|planned| carry_out(ctx, was, stamp, &planned))
            .is_ok();
    crate::settings::before::discarded(ctx, was);
    let running = placed && startable && proving::up(ctx, was, stack, &held).await.is_none();
    let runs = OptionFuture::from(running.then(|| told(ctx, (was, would)))).await;
    let (other, untold) = runs.map_or((None, None), |runs| (runs.other, runs.untold));
    crate::seed::run::aloud(ctx, &Vec::from_iter(untold)).await;
    let is_other = other.is_some();
    if is_other {
        proving::removed(ctx, was, (stack, &[])).await;
    }
    Restored {
        version: told_apart(was, would).0,
        placed: placed && !is_other,
        running: running && !is_other,
    }
}
