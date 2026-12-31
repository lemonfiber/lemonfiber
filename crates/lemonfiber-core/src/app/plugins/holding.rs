//! An act on a plugin that was agreed to, holding the stack while it works.
//!
//! Once the stack is held, an update that was cut off is settled and the record of what is
//! installed is read again, since the act waited for may have left the one and written the
//! other.

use std::path::Path;
use std::sync::Arc;

use futures_util::future::BoxFuture;

use super::{aside, fetching, following, installing, read, removing, updating, Consent, Errand};
use crate::app::engine::{self, Claim};
use crate::app::scheduled::{rested, Rested};
use crate::app::Ctx;
use crate::error::Problem;
use crate::plugin::{Installed, Installs, Register};
use crate::ports::narration::Silent;

/// What an install is called where it holds the stack.
const INSTALL: &str = "plugin install";

/// What an update is called there.
const UPDATE: &str = "plugin update";

/// What a removal is called there.
const REMOVE: &str = "plugin remove";

/// Carry an errand out over a directory this run can read: over the record `held`, and with
/// the stack held over the record as it stands then where `consent` agrees to it.
///
/// # Errors
///
/// Where another act holds the stack longer than this one waits, where an update that was cut
/// off cannot be settled, where the record cannot be read, and as [`answered`] and [`under`].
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
    let consent = &Box::pin(answered(ctx, &held, (path, from), errand, consent)).await?;
    let claim = engine::claimed(ctx, doing).await?;
    let done = Box::pin(async {
        aside::mended_under(ctx, &claim).await?;
        under(ctx, &claim, read(ctx)?, (path, from), errand, consent).await
    })
    .await;
    engine::released(claim).await;
    done
}

/// What `act` comes to, holding the stack as `doing` from before it reads the record of what is
/// installed until it has written it, so no other act writes back what this one ends.
///
/// # Errors
///
/// Where another act holds the stack longer than this one waits, or an update that was cut off
/// cannot be settled, and every refusal of `act`.
pub(crate) async fn while_held<T>(
    ctx: &Ctx,
    doing: &str,
    act: BoxFuture<'_, Result<T, Box<Problem>>>,
) -> Result<T, Box<Problem>> {
    let claim = engine::claimed(ctx, doing).await?;
    let done = match Box::pin(aside::mended_under(ctx, &claim)).await {
        Ok(()) => act.await,
        Err(why) => Err(why),
    };
    engine::released(claim).await;
    done
}

/// `consent` with every value the install recipes ask the operator for, asked of whoever is
/// present before the stack is held, once a rehearsal of the errand refuses nothing.
///
/// # Errors
///
/// Every refusal the rehearsal makes, and where a value asked for is not given.
async fn answered(
    ctx: &Ctx,
    held: &Register,
    (path, from): (&Path, Option<&fetching::Fetched<'_>>),
    errand: Errand<'_>,
    consent: &Consent,
) -> Result<Consent, Box<Problem>> {
    let read = crate::plugin::read_digested(path).ok();
    let asks = read.map(|read| read.manifest).filter(|manifest| {
        let present = ctx.asking.present() && !ctx.dry_run;
        present && following::unanswered(manifest, &consent.inputs)
    });
    let Some(manifest) = asks else {
        return Ok(consent.clone());
    };
    let rehearsing = ctx.clone().rehearsing().with_narrator(Arc::new(Silent));
    Box::pin(over(&rehearsing, held.clone(), path, from, errand, consent)).await?;
    following::consented(ctx.asking.as_ref(), &manifest, consent)
}

/// Carry an errand out over `source`, for an act that holds the stack and read the record
/// `held` while it did. An update keeps every service of the plugin run on a schedule from
/// running until it is done, which no act that calls this does already.
///
/// # Errors
///
/// Where a scheduled run of the plugin an update is of does not end, and every refusal the
/// errand makes.
pub(super) async fn under(
    ctx: &Ctx,
    claim: &Claim,
    held: Register,
    (path, from): (&Path, Option<&fetching::Fetched<'_>>),
    errand: Errand<'_>,
    consent: &Consent,
) -> Result<Installs, Box<Problem>> {
    let _rested = match errand {
        Errand::Update { plugin, .. } => Some(quiet(ctx, claim, UPDATE, held.holds(plugin)).await?),
        Errand::Install { .. } => None,
    };
    over(ctx, held, path, from, errand, consent).await
}

/// Keep every service of `versions` run on a schedule from running while `doing` replaces
/// what they keep, once each run that is going has ended.
///
/// # Errors
///
/// Where one does not end, with nothing stopped.
pub(super) async fn quiet<'a>(
    ctx: &Ctx,
    claim: &Claim,
    doing: &str,
    versions: impl IntoIterator<Item = &'a Installed>,
) -> Result<Rested, Box<Problem>> {
    let services: Vec<String> = versions
        .into_iter()
        .flat_map(super::offering::stopping)
        .collect();
    rested(ctx, claim, doing, Some(&services)).await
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
    let carrying: BoxFuture<'_, Result<Installs, Box<Problem>>> = match errand {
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
