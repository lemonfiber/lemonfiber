//! What an install takes up once it is recorded, and what it left.

use std::path::Path;

use crate::app::Ctx;
use crate::error::Problem;
use crate::plugin::running::Ran;
use crate::plugin::Installed;
use crate::seed::run::Followed;

/// What a recorded install took up once it held.
#[derive(Default)]
pub(super) struct TookUp {
    /// The forms its services wait for.
    pub(super) awaits: Vec<String>,
    /// What the steps after it came to.
    pub(super) followed: Followed,
    /// What each of its recipes that ran came to.
    pub(super) recipes_ran: Vec<Ran>,
}

/// What a recorded install of `would`, by its own `manifest`, takes up once it holds: each
/// service it leaves without a guard stopped, its runs
/// placed and owed, its guard journalled, its source kept, its conformance cleared, the steps
/// after it taken and its claim recipes run after those in `recipes_ran`.
///
/// # Errors
///
/// Where the guard it moves cannot be journalled, or a claim recipe does not hold.
pub(super) async fn took_up(
    ctx: &Ctx,
    (manifest, stack_manifest): (&lemonfiber_plugin::Manifest, &lemonfiber_manifest::Manifest),
    would: &Installed,
    (stack, path): (&Path, &Path),
    mut recipes_ran: Vec<Ran>,
) -> Result<TookUp, Box<Problem>> {
    let register = crate::app::plugins::read_or_empty(ctx);
    let unguarded = crate::app::plugins::unguarded::stopped(ctx, register.installed()).await;
    crate::app::hosting::runs_placed(ctx, std::slice::from_ref(would)).await;
    crate::app::scheduled::owe(ctx, std::slice::from_ref(would), None);
    crate::app::plugins::guarding::journalled(ctx, stack_manifest, would)?;
    crate::app::plugins::kept::kept(ctx, would, &crate::plugin::root(path));
    let _ = crate::app::plugins::conformance::cleared(ctx, &would.plugin);
    let mut followed = crate::seed::run::reinstalled(ctx).await;
    followed.unsettled.extend(unguarded);
    let awaits = crate::app::plugins::proving::waiting(ctx, stack_manifest, would, stack).await;
    let ran = crate::app::plugins::claimed::recorded(ctx, manifest, would, stack_manifest).await;
    recipes_ran.extend(crate::seed::run::or_aloud(ctx, ran, followed.watched.as_deref()).await?);
    Ok(TookUp {
        awaits,
        followed,
        recipes_ran,
    })
}
