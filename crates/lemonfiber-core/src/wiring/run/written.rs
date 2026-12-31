//! What a choice of filler writes: the choice, the project written over for it, and the end of
//! each approval it takes the ground from.

use super::kept;
use crate::app::plugins::writing;
use crate::app::Ctx;
use crate::error::{Diagnose, Problem};

/// The capability of the one renderer the core hands a key to.
const RENDERS: &str = lemonfiber_contract::capabilities::metrics::render::CAPABILITY;

/// Every setting of `writes` written to `path`, the project written over with `overwrites`, and
/// each grant `lapsing` from what is `installed` ended at `stamp`.
///
/// # Errors
///
/// At the first of them that could not be written.
pub(super) async fn settled_on(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    (mut installed, lapsing, stamp): (
        crate::plugin::Register,
        &[(String, crate::plugin::Grant)],
        crate::instant::Instant,
    ),
    (path, writes, overwrites): (
        &std::path::Path,
        Vec<(&'static str, String)>,
        &[writing::Overwrite],
    ),
) -> Result<(), Box<Problem>> {
    for (key, value) in writes {
        kept(path, key, &value)?;
    }
    writing::overwritten(ctx, overwrites, writing::WIRING)?;
    crate::app::plugins::granting::ended(ctx, &mut installed, lapsing, stamp).await?;
    crate::app::project::secrets_written(ctx, manifest, installed.installed())
        .as_ref()
        .map_err(crate::app::plugins::diagnosed)?;
    Ok(())
}

/// Take back the key the core minted for the metrics renderer `substitution` stops, where it
/// changes which one draws: before the choice is written, so one that ends part of the way
/// leaves no key to what it stops.
///
/// # Errors
///
/// Where the record of that key cannot be read or written.
pub(super) fn key_taken_back(
    ctx: &Ctx,
    substitution: &crate::wiring::Substitution,
) -> Result<crate::automations::Taken, Box<Problem>> {
    if substitution.capability != RENDERS {
        return Ok(crate::automations::Taken::default());
    }
    let stopped: Vec<&str> = substitution.stops.iter().map(String::as_str).collect();
    crate::automations::renderer_key_taken_back(ctx, &stopped)
        .map_err(|failure| Box::new(failure.problem()))
}
