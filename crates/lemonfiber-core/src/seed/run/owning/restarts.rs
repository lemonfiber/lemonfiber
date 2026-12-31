//! Starting again the upstream that takes a claim only once it restarts.

use async_trait::async_trait;

use crate::app::Ctx;
use crate::model::{Unclaimed, Unstopped};
use crate::ports::service::{Failure, Ownership};
use crate::seed::run::restarting::Restarting;
use crate::seed::{State, Wiring};

/// Starting again the upstream a claimed part's adapter fronts.
#[async_trait]
pub(crate) trait Restarts: Sync {
    /// Why the upstream may not start again now, so nothing it takes up only then is asked of
    /// its part; nothing where it may.
    async fn away(&self) -> Option<Failure> {
        None
    }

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
    /// The run it is claimed in, whose bound every wait for it keeps to.
    pub(crate) ctx: &'a crate::app::Ctx,
    /// The part, asked over `owner.claim`.
    pub(crate) part: &'a dyn Ownership,
    /// What starts its upstream again.
    pub(crate) restarts: &'a dyn Restarts,
}

/// The upstream a claim's adapter fronts, started again as a seed starts any service
/// again, journalled first, where the one gate passes it: as a first start's restart,
/// which comes before any proof owed it is asked, where a first start claims it, and as
/// a service named otherwise; and stopped again where lemonfiber does not then hold it,
/// unless a first start that stops what it could not claim itself is what claims it. A
/// sibling the gate holds is left as it is, and said so.
pub(crate) struct Restarted<'c> {
    /// The run it is started again in.
    pub(crate) ctx: &'c Ctx,
    /// The adapter and the upstream it fronts.
    pub(crate) restarting: Restarting,
    /// Whether it stops a part lemonfiber does not then hold itself.
    pub(crate) stops: bool,
    /// Each service a stop of it left running, with why.
    pub(crate) left: &'c Left,
}

/// What a seed's or a reset's stops of the parts it could not claim came to.
pub(crate) type Left = std::sync::Mutex<Shut>;

/// Each part a seed or a reset stopped again because it could not claim it, each service
/// such a stop left running, with why, and each upstream a claim started again that left
/// a sibling the one gate holds as it is.
#[derive(Debug, Default)]
pub(crate) struct Shut {
    /// Each part stopped again, with why lemonfiber could not claim it.
    pub(crate) stopped: Vec<Unclaimed>,
    /// Each service a stop left running, with why.
    pub(crate) left: Vec<Unstopped>,
    /// Each upstream a claim started again whose sibling was left as it is, and why.
    pub(crate) held: Vec<Wiring>,
}

#[async_trait]
impl Restarts for Restarted<'_> {
    async fn away(&self) -> Option<Failure> {
        away(self).await
    }

    async fn restarted(&self) -> Result<(), Failure> {
        restarted(self).await
    }

    async fn stopped_again(&self, why: &str) -> Option<Failure> {
        stopped_again(self, why).await
    }
}

/// Why `restarted`'s upstream may not start again now, naming it; nothing where it may.
async fn away(restarted: &Restarted<'_>) -> Option<Failure> {
    let detail = restarted.restarting.away(restarted.ctx).await?;
    Some(Failure::Refused {
        service: restarted.restarting.upstream().to_owned(),
        detail,
    })
}

/// `restarted`'s upstream started again, passed as a first start's restart where it does
/// not stop what it could not claim itself and as a service named otherwise, and each
/// sibling it left as it is said and kept among what it `left`.
async fn restarted(restarted: &Restarted<'_>) -> Result<(), Failure> {
    let chooser = if restarted.stops {
        crate::app::engine::Chooser::Naming
    } else {
        crate::app::engine::Chooser::Proving
    };
    let left = restarted
        .restarting
        .restarted(restarted.ctx, chooser)
        .await
        .map_err(|detail| Failure::Refused {
            service: restarted.restarting.upstream().to_owned(),
            detail,
        })?;
    if let Some(left) = left {
        restarted.ctx.narrator.say(&left).await;
        let upstream = restarted.restarting.upstream();
        if let Ok(mut shut) = restarted.left.lock() {
            shut.held.push(Wiring::settled(
                format!("{upstream} started again to take up its claim"),
                State::Restarted {
                    service: upstream.to_owned(),
                    left: Some(left),
                },
            ));
        }
    }
    Ok(())
}

/// `restarted`'s upstream stopped again as [`shut`] says.
async fn stopped_again(restarted: &Restarted<'_>, why: &str) -> Option<Failure> {
    let part = (restarted.restarting.upstream(), restarted.stops);
    shut(restarted.ctx, part, why, restarted.left).await
}

/// `part`, not held by lemonfiber or by somebody else as `why` says, stopped again with
/// each service started with it, and refused saying so, where it `stops` a part left so
/// and the run is not one that only says what it would do, each service the stop left
/// running added to `left`; nothing otherwise. Boxed: the stop runs the engine, whose
/// start claims parts as this does.
pub(super) fn shut<'a>(
    ctx: &'a Ctx,
    (part, stops): (&'a str, bool),
    why: &'a str,
    left: &'a Left,
) -> futures_util::future::BoxFuture<'a, Option<Failure>> {
    Box::pin(async move {
        if !stops || ctx.dry_run {
            return None;
        }
        let (detail, running) = crate::app::engine::first::stopped_open(ctx, part, why).await;
        if let Ok(mut shut) = left.lock() {
            shut.left.extend(running);
            let held = crate::app::engine::first::withheld::held(ctx);
            shut.stopped.push(Unclaimed {
                service: part.to_owned(),
                adapter: None,
                why: crate::app::engine::first::withheld::text(held.as_deref(), why),
            });
        }
        Some(Failure::Refused {
            service: part.to_owned(),
            detail,
        })
    })
}
