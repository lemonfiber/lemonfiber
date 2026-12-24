//! Asking a part's claim, and judging who holds it once it has settled: a part lemonfiber
//! or somebody else does not then hold is stopped again where what claims it stops one so.

use super::Reaching;
use crate::ports::service::{Claim, Failure, Owner, Ownership};

/// Who holds `part` once it has settled: `first`, or where that says it is settling,
/// who holds it after asking again within a restart's patience, through the moments its
/// upstream does not answer while it starts again.
async fn settled(part: &dyn Ownership, first: Result<Owner, Failure>) -> Result<Owner, Failure> {
    if !matches!(first, Ok(Owner::Settling)) {
        return first;
    }
    crate::patience::RESTART
        .until(
            || part.owner(),
            |owner| {
                !matches!(
                    owner,
                    Ok(Owner::Settling) | Err(Failure::Unavailable { .. })
                )
            },
        )
        .await
}

/// Claim the part `reaching` reaches, and say who holds it once it has settled: where it
/// takes the claim only once its upstream restarts, once that has started again, and
/// where the claim went unanswered, as a part restarting to take it up goes, who holds it
/// once it answers again. A part not then held by lemonfiber or by somebody else is
/// stopped again, where what restarted it stops one so, and refused saying so, as is one
/// whose claim was refused that its adapter does not then say is held.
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
    match reaching.part.claim().await {
        Ok(Claim::Held(owner)) => {
            let owner = settled(reaching.part, Ok(owner)).await;
            (true, closed(reaching, owner).await)
        }
        Ok(Claim::Restarting(_)) => {
            let owner = match reaching.restarts.restarted().await {
                Ok(()) => held(reaching.part).await,
                Err(unrestarted) => Err(unrestarted),
            };
            (true, closed(reaching, owner).await)
        }
        Err(Failure::Unavailable { .. }) => {
            let owner = settled(reaching.part, Ok(Owner::Settling)).await;
            (false, closed(reaching, owner).await)
        }
        Err(refused) => match held(reaching.part).await {
            Ok(Owner::Ours | Owner::Theirs) => (false, Err(refused)),
            _ => (false, closed(reaching, Err(refused)).await),
        },
    }
}

/// `owner`, where lemonfiber or somebody else holds the part; otherwise the part stopped
/// again and refused, where what restarted it stops one so.
async fn closed(reaching: Reaching<'_>, owner: Result<Owner, Failure>) -> Result<Owner, Failure> {
    let why = match &owner {
        Ok(Owner::Ours | Owner::Theirs) => return owner,
        Ok(Owner::Open) => "it answers that anybody may still take it".to_owned(),
        Ok(Owner::Settling) => "it was still taking up its claim".to_owned(),
        Err(failure) => failure.to_string(),
    };
    reaching
        .restarts
        .stopped_again(&why)
        .await
        .map_or(owner, Err)
}

/// Who holds `part` once it has settled, changing nothing.
///
/// # Errors
///
/// Returns [`Failure`] where it could not be asked.
pub(crate) async fn held(part: &dyn Ownership) -> Result<Owner, Failure> {
    settled(part, part.owner().await).await
}
