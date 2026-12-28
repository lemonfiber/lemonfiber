//! A seed holding the stack: a pass at a time, and let go of in between, where it only waits
//! for services that do not answer yet.

use super::{again, listening};
use crate::app::engine::{claimed, released};
use crate::app::Ctx;
use crate::error::Problem;
use crate::listener::Drawing;
use crate::seed::OPERATION;

/// Wire the stack, and try each connection the pass found not answering again after the
/// rest of it, as [`again::UNANSWERED`] allows: a service still starting when it was
/// reached answers within it. Once the passes are done, each claim recipe whose part
/// answers `Ours` and that has not held since its plugin was installed or updated runs. The
/// listener the stack's services reach the core at is served throughout.
pub(crate) async fn seed(ctx: &Ctx, adopt: bool) -> Result<crate::seed::Report, Box<Problem>> {
    let served = Box::pin(listening::served(ctx, Drawing::Afresh)).await;
    let first = Box::pin(held(ctx, adopt)).await?;
    let mut report = again::settled(first, again::UNANSWERED, || Box::pin(held(ctx, adopt))).await;
    report.wirings.extend(claiming(ctx).await);
    report.wirings.extend(listening::left(ctx, served).await);
    Ok(report)
}

/// [`super::pass`], holding the stack from before it reads anything until it ends: over the
/// settings as they stand once it does, since the operation it waited for may have changed
/// them.
///
/// # Errors
///
/// Where another operation holds the stack longer than this waits, where the settings cannot
/// be read, and what [`super::pass`] refuses.
async fn held(ctx: &Ctx, adopt: bool) -> Result<crate::seed::Report, Box<Problem>> {
    let claim = claimed(ctx, OPERATION).await?;
    let passed = async {
        let now = ctx.as_it_stands(false).await?.holding(&claim);
        Box::pin(super::pass(&now, adopt)).await
    }
    .await;
    released(claim).await;
    passed
}

/// Each claim recipe a seed finds waiting run, holding the stack: what each came to, or that
/// none ran and why where the stack could not be held.
async fn claiming(ctx: &Ctx) -> Vec<crate::seed::Wiring> {
    let claim = match claimed(ctx, OPERATION).await {
        Ok(claim) => claim,
        Err(refused) => {
            let state = crate::seed::State::Failed {
                detail: refused.summary.clone(),
            };
            return vec![crate::seed::Wiring::settled(
                CLAIM_RECIPES.to_owned(),
                state,
            )];
        }
    };
    let ran = crate::app::plugins::claimed::seeded(&ctx.holding(&claim)).await;
    released(claim).await;
    ran
}

/// What the claim recipes are called where none could be run.
const CLAIM_RECIPES: &str = "What a claimed part's plugin runs once";
