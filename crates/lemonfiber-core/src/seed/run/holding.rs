//! A seed holding the stack: a pass at a time, and let go of in between, where it only waits
//! for services that do not answer yet.

use super::{again, listening};
use crate::app::engine::{claimed, released, Claim};
use crate::app::Ctx;
use crate::error::Problem;
use crate::listener::{Drawing, Served};
use crate::seed::{Report, State, Wiring, OPERATION};

/// The listener a seed is served, or why nothing serves it.
type Listening = Option<Result<Served, String>>;

/// Wire the stack, and try each connection the pass found not answering again after the
/// rest of it, as [`again::UNANSWERED`] allows: a service still starting when it was
/// reached answers within it. Once the passes are done, each claim recipe whose part
/// answers `Ours` and that has not held since its plugin was installed or updated runs. The
/// listener the stack's services reach the core at is served throughout.
///
/// # Errors
///
/// What the first pass refuses, and where another operation holds the stack longer than that
/// pass waits for it.
pub(crate) async fn seed(ctx: &Ctx, adopt: bool) -> Result<Report, Box<Problem>> {
    let (first, served) = Box::pin(first(ctx, adopt)).await?;
    let mut report = again::settled(first, again::UNANSWERED, || Box::pin(later(ctx, adopt))).await;
    report.wirings.extend(claiming(ctx).await);
    report.wirings.extend(listening::left(ctx, served).await);
    Ok(report)
}

/// The first pass, holding the stack from before the listener's port is drawn, and the
/// listener, which goes on being served.
async fn first(ctx: &Ctx, adopt: bool) -> Result<(Report, Listening), Box<Problem>> {
    let claim = claimed(ctx, OPERATION).await?;
    let passed = async {
        let now = ctx.as_it_stands(false).await?;
        let served = Box::pin(listening::served(&now, Drawing::Afresh)).await;
        let now = claim.working(&now);
        Ok((Box::pin(super::pass(&now, adopt)).await?, served))
    }
    .await;
    released(claim).await;
    passed
}

/// A pass after the first, holding the stack anew.
async fn later(ctx: &Ctx, adopt: bool) -> Result<Report, Box<Problem>> {
    let (now, claim) = anew(ctx).await?;
    let passed = Box::pin(super::pass(&now, adopt)).await;
    released(claim).await;
    passed
}

/// The stack held again, and the settings as they stand once it is: the operation this waited
/// for may have changed them. A rehearsal, which holds nothing, said what holds the stack
/// before its first pass and says it no more. One told to take the stack by force took it for
/// that pass, and from nobody who has held it since.
///
/// # Errors
///
/// Where another operation holds the stack longer than this waits, and where the settings
/// cannot be read.
async fn anew(ctx: &Ctx) -> Result<(Ctx, Claim), Box<Problem>> {
    let claim = if ctx.dry_run {
        Claim::nothing()
    } else {
        let mut waiting = ctx.clone();
        waiting.force = false;
        claimed(&waiting, OPERATION).await?
    };
    match ctx.as_it_stands(false).await {
        Ok(now) => Ok((claim.working(&now), claim)),
        Err(unread) => {
            released(claim).await;
            Err(unread)
        }
    }
}

/// Each claim recipe a seed finds waiting run, holding the stack: what each came to, or that
/// none ran and why where the stack could not be held. The stack is not asked for where no
/// plugin declares one.
async fn claiming(ctx: &Ctx) -> Vec<Wiring> {
    if !crate::app::plugins::claimed::declared(ctx) {
        return Vec::new();
    }
    let (now, claim) = match anew(ctx).await {
        Ok(held) => held,
        Err(refused) => {
            let state = State::Failed {
                detail: refused.with_why(),
            };
            return vec![Wiring::settled(CLAIM_RECIPES.to_owned(), state)];
        }
    };
    let ran = crate::app::plugins::claimed::seeded(&now).await;
    released(claim).await;
    ran
}

/// What the claim recipes are called where none could be run.
const CLAIM_RECIPES: &str = "What a claimed part's plugin runs once";
