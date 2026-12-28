//! An update that was cut off, put back by the next act.

use std::path::PathBuf;

use futures_util::future::BoxFuture;

use crate::app::plugins::updating::{brought_in, opened};
use crate::app::{record, Ctx};
use crate::error::Problem;
use crate::plugin::Installed;
use crate::seed::run::owning;

use super::refused::{cut_off, left};
use super::{alone, dropped, held, put_back, Aside, ABOUT, COMING};

/// Put back each version an update that was cut off took off, with its data, or finish the
/// update where the record already names the version it brought. Nothing where none was cut
/// off, where an update is running, or on a run that only says what it would do.
///
/// # Errors
///
/// Where one could not be put back, naming its plugin and what stands in the way.
pub(crate) fn mended(ctx: &Ctx) -> BoxFuture<'_, Result<(), Box<Problem>>> {
    Box::pin(all_settled(ctx))
}

/// [`mended`], each in turn.
async fn all_settled(ctx: &Ctx) -> Result<(), Box<Problem>> {
    let begun = begun(ctx);
    if ctx.dry_run || begun.is_empty() {
        return Ok(());
    }
    let Ok(_alone) = alone(ctx, "") else {
        return Ok(());
    };
    for at in begun {
        match record::read::<Option<Aside>>(Some(&at.join(ABOUT)))? {
            Some(aside) => settled(ctx, &aside).await?,
            None => {
                let _ = std::fs::remove_dir_all(at);
            }
        }
    }
    Ok(())
}

/// The directory of each update that has not held.
fn begun(ctx: &Ctx) -> Vec<PathBuf> {
    super::root(ctx)
        .and_then(|root| std::fs::read_dir(root).ok())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|one| one.file_name().to_string_lossy().ends_with(COMING))
        .map(|one| one.path())
        .collect()
}

/// Whether `one` and `other` are the same version, installed by the same act.
fn is_same(one: &Installed, other: &Installed) -> bool {
    one.version == other.version
        && one.manifest == other.manifest
        && one.installed_at == other.installed_at
}

/// Bring the plugin of `aside`, whose update was cut off, to the version the record names.
///
/// # Errors
///
/// Where it could not be.
async fn settled(ctx: &Ctx, aside: &Aside) -> Result<(), Box<Problem>> {
    let (was, to) = (&aside.was, &aside.to);
    let register = super::super::read(ctx)?;
    match register.holds(&was.plugin) {
        None => {
            dropped(ctx, aside);
            return Ok(());
        }
        Some(now) if is_same(now, to) => {
            crate::settings::before::discarded(ctx, to);
            owning::carried(ctx, (was, to), &[]);
            brought_in(ctx, was, to).await;
            held(ctx, aside);
            let_in(ctx, aside).await;
            return Ok(());
        }
        Some(_) => {}
    }
    let refused = |why: &str| Box::new(cut_off(was, to, why));
    let stack = crate::app::project::directory(ctx)
        .ok_or_else(|| refused("this machine has no stack directory"))?;
    let running = ctx.seams.engine.list(&ctx.settings.project).await;
    running.map_err(|why| refused(&crate::settings::unread(&why)))?;
    ctx.narrator
        .say(&format!(
            "an update of {} to {} was cut off: {} is put back on, with its data",
            was.plugin, to.version, was.version
        ))
        .await;
    let (back, restored) = put_back(ctx, aside, &register, &stack).await;
    if restored.placed {
        let_in(ctx, aside).await;
        Ok(())
    } else {
        Err(refused(&left(&back)))
    }
}

/// Start what the undo of `aside` stopped so the household could not come in, saying what of
/// it did not start.
async fn let_in(ctx: &Ctx, aside: &Aside) {
    if let Some(unrisen) = opened(ctx, &aside.shut).await {
        ctx.narrator.say(&unrisen).await;
    }
}
