//! What a version of a plugin starts on, fetched before anything it stands in place of stops
//! and before anything of it is written: one that cannot be leaves the machine as it is.

use super::super::project::{Asked, fetched_ahead};
use super::{planned, proving};
use crate::app::Ctx;
use crate::error::Problem;
use crate::plugin::{Installed, told_apart};

/// Fetch what an install of `would` starts on, but each of `held`, held back until the
/// operator gives what it needs; what the engine's host was asked on the way.
///
/// # Errors
///
/// Where it cannot be, with nothing written and nothing stopped.
pub(super) async fn installing(
    ctx: &Ctx,
    would: &Installed,
    held: &[String],
) -> Result<Asked, Box<Problem>> {
    let still = "Nothing was installed, and nothing was stopped.";
    fetched(ctx, would, held, still).await
}

/// Fetch what putting `would` on in place of `was` starts on, as [`installing`] does.
///
/// # Errors
///
/// Where it cannot be, saying that `was` still runs.
pub(super) async fn replacing(
    ctx: &Ctx,
    (was, would): (&Installed, &Installed),
    held: &[String],
) -> Result<Asked, Box<Problem>> {
    let still = format!(
        "Nothing was stopped: {} still runs {}.",
        was.plugin,
        told_apart(was, would).0
    );
    fetched(ctx, would, held, &still).await
}

/// Ask the engine's host what starting `would` reads of it, which fetches what asks it, then
/// fetch each image its services but each of `held` start on.
///
/// # Errors
///
/// Where a service of it is held back since the host was not asked, or an image is not
/// fetched, saying `still` of the machine.
async fn fetched(
    ctx: &Ctx,
    would: &Installed,
    held: &[String],
    still: &str,
) -> Result<Asked, Box<Problem>> {
    let staying = |mut refused: Box<Problem>| {
        refused.meaning = format!("{} {still}", refused.meaning);
        refused
    };
    let asked = planned::asked(ctx, would).await;
    if asked.fencing.is_some() {
        planned::fenced(ctx, would, &asked).map_err(staying)?;
    }
    let (_, starting) = proving::addressing(ctx, would, held);
    let ending = planned::ending(ctx, std::slice::from_ref(would)).await;
    let (project, _) = ending.unwrap_or_default();
    fetched_ahead(ctx, &project, &starting)
        .await
        .map_err(staying)?;
    Ok(asked)
}
