//! Asking a part's claim, and judging who holds it once it has settled: a part lemonfiber
//! or somebody else does not then hold is stopped again where what claims it stops one so.

use super::Reaching;
use crate::app::Ctx;
use crate::ports::service::{Claim, Failure, Owner, Ownership};

/// Whether `owner` says nothing yet of who holds a part: it is settling, or its upstream
/// did not answer.
fn unsettled(owner: &Result<Owner, Failure>) -> bool {
    matches!(
        owner,
        Ok(Owner::Settling) | Err(Failure::Unavailable { .. })
    )
}

/// Who holds `part` once it has settled: `first`, or where that says it is settling or
/// its upstream did not answer, who holds it after asking again within a restart's
/// patience and the bound `ctx` is held to, through the moments its upstream does not answer
/// while it starts again.
async fn settled(
    ctx: &Ctx,
    part: &dyn Ownership,
    first: Result<Owner, Failure>,
) -> Result<Owner, Failure> {
    let asked = |owner: &Result<Owner, Failure>| !unsettled(owner);
    ctx.until(
        crate::patience::RESTART,
        Some(first),
        || part.owner(),
        asked,
    )
    .await
    .unwrap_or(Ok(Owner::Settling))
}

/// Claim the part `reaching` reaches, and say who holds it once it has settled: where it
/// takes the claim only once its upstream restarts, once that has started again, and
/// where the claim went unanswered, as a part restarting to take it up goes, who holds it
/// once it answers again; where it was refused, who its adapter then says holds it. A
/// part not then held by lemonfiber or by somebody else is stopped again, where what
/// restarted it stops one so, and refused saying so.
///
/// # Errors
///
/// Returns [`Failure`] where it could not be asked, or its upstream not started again.
pub(crate) async fn claimed(reaching: Reaching<'_>) -> Result<Owner, Failure> {
    claimed_answering(reaching).await.1
}

/// [`claimed`], beside whether the part answered the claim, so taking up any code it
/// was handed.
pub(super) async fn claimed_answering(reaching: Reaching<'_>) -> (bool, Result<Owner, Failure>) {
    let (taken, owner, _) = claimed_reading(reaching).await;
    (taken, owner)
}

/// What [`claimed`] comes to, and whether its adapter said nobody holds the part once its
/// claim was refused.
pub(super) async fn claimed_seen(reaching: Reaching<'_>) -> (Result<Owner, Failure>, bool) {
    let (_, owner, open) = claimed_reading(reaching).await;
    (owner, open)
}

/// [`claimed_answering`], and whether its adapter said nobody holds the part once its
/// claim was refused.
async fn claimed_reading(reaching: Reaching<'_>) -> (bool, Result<Owner, Failure>, bool) {
    if let Some(away) = reaching.restarts.away().await {
        return (false, closed(reaching, Err(away)).await, false);
    }
    match reaching.part.claim().await {
        Ok(Claim::Held(owner)) => {
            let owner = settled(reaching.ctx, reaching.part, Ok(owner)).await;
            (true, closed(reaching, owner).await, false)
        }
        Ok(Claim::Restarting(_)) => {
            let owner = match reaching.restarts.restarted().await {
                Ok(()) => held(reaching.ctx, reaching.part).await,
                Err(unrestarted) => Err(unrestarted),
            };
            (true, closed(reaching, owner).await, false)
        }
        Err(Failure::Unavailable { .. }) => {
            let owner = settled(reaching.ctx, reaching.part, Ok(Owner::Settling)).await;
            (false, closed(reaching, owner).await, false)
        }
        Err(refused) => match held(reaching.ctx, reaching.part).await {
            Ok(owner @ (Owner::Ours | Owner::Theirs)) => (false, Ok(owner), false),
            seen => {
                let open = matches!(seen, Ok(Owner::Open));
                (false, closed(reaching, Err(refused)).await, open)
            }
        },
    }
}

/// `owner`, where lemonfiber or somebody else holds the part; otherwise the part stopped
/// again and refused, where what restarted it stops one so.
pub(super) async fn closed(
    reaching: Reaching<'_>,
    owner: Result<Owner, Failure>,
) -> Result<Owner, Failure> {
    let Some(why) = unheld(&owner) else {
        return owner;
    };
    reaching
        .restarts
        .stopped_again(&why)
        .await
        .map_or(owner, Err)
}

/// The part `part`, held by nobody lemonfiber trusts as `why` says, where `stops` stopped
/// again with each service started with it, the stop said, and each service it left
/// running added to `left`; `kept`, how it stands, otherwise.
pub(super) async fn closed_unclaimed(
    (ctx, left): (&Ctx, &super::restarts::Left),
    (part, stops): (&str, bool),
    why: String,
    kept: crate::seed::State,
) -> crate::seed::State {
    super::restarts::shut(ctx, (part, stops), &why, left)
        .await
        .map_or(kept, |stopped| crate::seed::unreached(&stopped))
}

/// Why nobody `owner` says lemonfiber trusts holds the part; nothing where lemonfiber or
/// somebody else does.
pub(super) fn unheld(owner: &Result<Owner, Failure>) -> Option<String> {
    match owner {
        Ok(Owner::Ours | Owner::Theirs) => None,
        Ok(Owner::Open) => Some("it answers that anybody may still take it".to_owned()),
        Ok(Owner::Settling) => Some("it was still taking up its claim".to_owned()),
        Err(failure) => Some(failure.to_string()),
    }
}

/// Who holds `part` once it has settled, changing nothing.
///
/// # Errors
///
/// Returns [`Failure`] where it could not be asked.
pub(crate) async fn held(ctx: &Ctx, part: &dyn Ownership) -> Result<Owner, Failure> {
    settled(ctx, part, part.owner().await).await
}
