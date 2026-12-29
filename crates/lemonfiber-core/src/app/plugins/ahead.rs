//! What a version of a plugin starts on, fetched before anything it stands in place of stops
//! and before anything of it is written: one that cannot be leaves the machine as it is.

use lemonfiber_manifest::Manifest;

use super::super::project::{fetched_ahead, Asked, Networking};
use super::{planned, proving};
use crate::app::Ctx;
use crate::error::Problem;
use crate::plugin::Installed;

/// Fetch what an install of `would` starts on, but each of `held`, held back until the
/// operator gives what it needs, then ready its networks beside the stack's `manifest`: what
/// was made of them.
///
/// # Errors
///
/// Where it cannot be fetched, with nothing written and nothing stopped, a network cannot be
/// made, or a fenced service of it is held back.
pub(super) async fn installing(
    ctx: &Ctx,
    manifest: &Manifest,
    would: &Installed,
    held: &[String],
) -> Result<Networking, Box<Problem>> {
    let still = "Nothing was installed, and nothing was stopped.";
    let asked = fetched(ctx, would, held, still).await?;
    let networking = planned::networked(ctx, manifest, would).await?;
    planned::fenced(ctx, would, &asked)?;
    Ok(networking)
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
        was.plugin, was.version
    );
    fetched(ctx, would, held, &still).await
}

/// Ask the engine's host what starting `would` reads of it, which fetches what asks it, then
/// fetch each image its services but each of `held` start on. The listener they reach the core
/// at is served from then until the act ends.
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
    let staying = |mut refused: Problem| {
        refused.meaning = format!("{} {still}", refused.meaning);
        Box::new(refused)
    };
    let mut asked = planned::asked(ctx, would).await;
    ctx.act.hold(asked.listening.take());
    if asked.fencing.is_some() {
        planned::fenced(ctx, would, &asked).map_err(|refused| staying(*refused))?;
    }
    let (_, starting) = proving::addressing(ctx, would, held);
    let ending = planned::ending(ctx, std::slice::from_ref(would)).await;
    let (project, _) = ending.unwrap_or_default();
    fetched_ahead(ctx, &project, &starting)
        .await
        .map_err(staying)?;
    Ok(asked)
}
