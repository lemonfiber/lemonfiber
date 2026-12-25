//! Asking a part's claim, and who holds it once it has settled.

use super::Reaching;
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
/// patience, through the moments its upstream does not answer while it starts again.
async fn settled(part: &dyn Ownership, first: Result<Owner, Failure>) -> Result<Owner, Failure> {
    if !unsettled(&first) {
        return first;
    }
    crate::patience::RESTART
        .until(|| part.owner(), |owner| !unsettled(owner))
        .await
}

/// Claim the part `reaching` reaches, and say who holds it once it has settled: where it
/// takes the claim only once its upstream restarts, once that has started again, and
/// where the claim went unanswered, as a part restarting to take it up goes, who holds it
/// once it answers again; where it is refused, as [`after_refusal`] says.
///
/// # Errors
///
/// Returns [`Failure`] where it could not be asked, or its upstream not started again, or
/// the refusal where its adapter does not then say who holds it.
pub(crate) async fn claimed(reaching: Reaching<'_>) -> Result<Owner, Failure> {
    claimed_seen(reaching).await.0
}

/// What [`claimed`] comes to, and whether its adapter said nobody holds the part once its
/// claim was refused.
pub(crate) async fn claimed_seen(reaching: Reaching<'_>) -> (Result<Owner, Failure>, bool) {
    match reaching.part.claim().await {
        Ok(Claim::Held(owner)) => (settled(reaching.part, Ok(owner)).await, false),
        Ok(Claim::Restarting(_)) => match reaching.restarts.restarted().await {
            Ok(()) => (held(reaching.part).await, false),
            Err(failure) => (Err(failure), false),
        },
        Err(Failure::Unavailable { .. }) => {
            (settled(reaching.part, Ok(Owner::Settling)).await, false)
        }
        Err(refused) => after_refusal(reaching.part, refused).await,
    }
}

/// Who holds `part` once a claim of it was `refused`: lemonfiber or somebody else, where
/// its adapter says so; the refusal otherwise. Beside it, whether its adapter said nobody
/// holds it.
async fn after_refusal(part: &dyn Ownership, refused: Failure) -> (Result<Owner, Failure>, bool) {
    match held(part).await {
        Ok(owner @ (Owner::Ours | Owner::Theirs)) => (Ok(owner), false),
        Ok(Owner::Open) => (Err(refused), true),
        _ => (Err(refused), false),
    }
}

/// Who holds `part` once it has settled, changing nothing.
///
/// # Errors
///
/// Returns [`Failure`] where it could not be asked.
pub(crate) async fn held(part: &dyn Ownership) -> Result<Owner, Failure> {
    settled(part, part.owner().await).await
}
