//! An act on a plugin that was agreed to, holding the stack while it works.
//!
//! Once the stack is held, an update that was cut off is settled and the record of what is
//! installed is read again, since the act waited for may have left the one and written the
//! other.

use std::future::Future;
use std::path::Path;
use std::pin::Pin;

use super::{aside, fetching, installing, read, removing, updating, Consent, Errand};
use crate::app::engine::{self, Claim};
use crate::app::Ctx;
use crate::error::Problem;
use crate::plugin::{Installs, Register};

/// What an install is called where it holds the stack.
const INSTALL: &str = "plugin install";

/// What an update is called there.
const UPDATE: &str = "plugin update";

/// What a removal is called there.
const REMOVE: &str = "plugin remove";

/// An errand under way, whichever it is.
type Carrying<'a> = Pin<Box<dyn Future<Output = Result<Installs, Box<Problem>>> + Send + 'a>>;

/// Carry an errand out over a directory this run can read: over the record `held`, and with
/// the stack held over the record as it stands then where `consent` agrees to it.
///
/// # Errors
///
/// Where another act holds the stack longer than this one waits, where an update that was cut
/// off cannot be settled, where the record cannot be read, and every refusal the errand makes.
pub(super) async fn carried(
    ctx: &Ctx,
    held: Register,
    path: &Path,
    from: Option<&fetching::Fetched<'_>>,
    errand: Errand<'_>,
    consent: &Consent,
) -> Result<Installs, Box<Problem>> {
    if consent.agreement.is_none() {
        return Box::pin(over(ctx, held, path, from, errand, consent)).await;
    }
    let doing = match errand {
        Errand::Install { .. } => INSTALL,
        Errand::Update { .. } => UPDATE,
    };
    let claim = engine::claimed(ctx, doing).await?;
    let done = Box::pin(async {
        aside::mended_under(ctx, &claim).await?;
        over(ctx, read(ctx)?, path, from, errand, consent).await
    })
    .await;
    engine::released(claim).await;
    done
}

/// Carry an errand out over `source`, for an act that holds the stack and read the record
/// `held` while it did.
///
/// # Errors
///
/// Every refusal the errand makes.
pub(super) async fn under(
    ctx: &Ctx,
    _claim: &Claim,
    held: Register,
    (path, from): (&Path, Option<&fetching::Fetched<'_>>),
    errand: Errand<'_>,
    consent: &Consent,
) -> Result<Installs, Box<Problem>> {
    over(ctx, held, path, from, errand, consent).await
}

/// The errand itself.
async fn over(
    ctx: &Ctx,
    held: Register,
    path: &Path,
    from: Option<&fetching::Fetched<'_>>,
    errand: Errand<'_>,
    consent: &Consent,
) -> Result<Installs, Box<Problem>> {
    let signers = errand.signers();
    let carrying: Carrying<'_> = match errand {
        Errand::Install { .. } => {
            Box::pin(installing::install(ctx, held, path, from, signers, consent))
        }
        Errand::Update { plugin, .. } => Box::pin(updating::update(
            ctx, held, plugin, path, from, signers, consent,
        )),
    };
    carrying.await
}

/// Take `plugin` off, holding the stack as [`carried`] does. An update of it that was cut off
/// goes with it rather than being settled.
///
/// # Errors
///
/// Where another act holds the stack longer than this one waits, where the record cannot be
/// read, and every refusal a removal makes.
pub(super) async fn removed(
    ctx: &Ctx,
    held: Register,
    plugin: &str,
    consent: &Consent,
) -> Result<Installs, Box<Problem>> {
    if consent.agreement.is_none() {
        return Box::pin(removing::remove(ctx, held, plugin, consent)).await;
    }
    let claim = engine::claimed(ctx, REMOVE).await?;
    let done = Box::pin(async { removing::remove(ctx, read(ctx)?, plugin, consent).await }).await;
    engine::released(claim).await;
    done
}
