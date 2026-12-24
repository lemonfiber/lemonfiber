//! Starting again the upstream that takes a claim only once it restarts.

use async_trait::async_trait;

use crate::app::Ctx;
use crate::ports::service::{Failure, Ownership};
use crate::seed::run::restarting::Restarting;

/// Starting again the upstream a claimed part's adapter fronts.
#[async_trait]
pub(crate) trait Restarts: Sync {
    /// The upstream started again and its adapter waited on until it says it answers.
    ///
    /// # Errors
    ///
    /// The [`Failure`] naming the upstream, where it could not be started again.
    async fn restarted(&self) -> Result<(), Failure>;

    /// The upstream, not held by lemonfiber or by somebody else once it was claimed, as
    /// `why` says, stopped again with each service started with it, and why, where what
    /// claims it stops a part left so itself; nothing where it is reported and left
    /// running, or where what started it stops it.
    async fn stopped_again(&self, _why: &str) -> Option<Failure> {
        None
    }
}

/// A part as a claim reaches it: over `owner.claim`, and its upstream started again where
/// it takes a claim only once it restarts.
#[derive(Clone, Copy)]
pub(crate) struct Reaching<'a> {
    /// The part, asked over `owner.claim`.
    pub(crate) part: &'a dyn Ownership,
    /// What starts its upstream again.
    pub(crate) restarts: &'a dyn Restarts,
}

/// The upstream a seed's adapter fronts, started again as a seed starts any service again,
/// journalled first, where the one gate passes it as a claim's restart, which comes before
/// any proof owed it is asked; and stopped again where lemonfiber does not then hold it,
/// unless a first start that stops what it could not claim itself is what claims it.
pub(crate) struct Restarted<'c> {
    /// The run it is started again in.
    pub(crate) ctx: &'c Ctx,
    /// The adapter and the upstream it fronts.
    pub(crate) restarting: Restarting,
    /// Whether it stops a part lemonfiber does not then hold itself.
    pub(crate) stops: bool,
}

#[async_trait]
impl Restarts for Restarted<'_> {
    async fn restarted(&self) -> Result<(), Failure> {
        self.restarting
            .restarted(self.ctx, crate::app::engine::Chooser::Proving)
            .await
            .map(|_| ())
            .map_err(|detail| Failure::Refused {
                service: self.restarting.upstream().to_owned(),
                detail,
            })
    }

    async fn stopped_again(&self, why: &str) -> Option<Failure> {
        stopped_again(self, why).await
    }
}

/// `restarted`'s upstream stopped again with each service started with it, and refused as
/// `why` says, where it stops a part lemonfiber does not then hold itself; nothing where
/// what started it stops it.
async fn stopped_again(restarted: &Restarted<'_>, why: &str) -> Option<Failure> {
    if !restarted.stops {
        return None;
    }
    let upstream = restarted.restarting.upstream();
    Some(Failure::Refused {
        service: upstream.to_owned(),
        detail: crate::app::engine::first::stopped_open(restarted.ctx, upstream, why).await,
    })
}
