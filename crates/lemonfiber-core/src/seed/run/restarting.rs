//! An upstream started again to take up what its adapter applied, and its rehearsal sibling
//! with it, each journalled as a restart of that service, its adapter asked nothing else
//! until it says the upstream answers.

use std::future::Future;

use lemonfiber_contract::Contracted;

use super::Ctx;
use crate::app::engine::Chooser;
use crate::journal::{Change, Kind};
use crate::ports::service::{Applied, Failure};
use crate::seed::State;
use crate::stack::closure::Plan;
use crate::stack::compose::{build, Action};
use crate::wiring::{Filler, Fillers};

/// An adapter, the upstream it fronts and the sibling it configures as that upstream's
/// rehearsal: the services started again where what it applied is in force only once they
/// restart.
pub(crate) struct Restarting {
    adapter: Contracted,
    upstream: String,
    rehearsal: Option<String>,
}

impl Restarting {
    /// `adapter`, asked as `asker`, and the upstream `asker` fronts among `fillers`; the
    /// asker itself where it fronts none.
    pub(super) fn of(fillers: &Fillers, asker: &Filler, adapter: Contracted) -> Self {
        Self {
            adapter,
            upstream: fillers.fronted_by(asker).unwrap_or(asker).id.clone(),
            rehearsal: asker.rehearsal.clone(),
        }
    }

    /// What `applying` comes to once it is taken up, as [`Self::taken_up`] says it, `applying`
    /// run only where the upstream may start again.
    pub(super) async fn applied(
        &self,
        ctx: &Ctx,
        applying: impl Future<Output = Result<Applied, Failure>> + Send,
    ) -> State {
        match self.away(ctx).await {
            Some(reason) => State::Skipped { reason },
            None => self.taken_up(ctx, applying.await).await,
        }
    }

    /// Why nothing the upstream or its rehearsal sibling takes up only once it starts again is
    /// to be written now, the data location one of them mounts not being there; nothing where
    /// they may start.
    pub(super) async fn away(&self, ctx: &Ctx) -> Option<String> {
        let starting: Vec<String> = std::iter::once(self.upstream.clone())
            .chain(self.rehearsal.clone())
            .collect();
        away(ctx, &starting).await
    }

    /// The adapter, to ask it what it fronts.
    pub(super) const fn adapter(&self) -> &Contracted {
        &self.adapter
    }

    /// The upstream started again, by id.
    pub(super) fn upstream(&self) -> &str {
        &self.upstream
    }

    /// What a rehearsal of writing `ours` over `yours` says: the write, and that the
    /// upstream may restart to take it up.
    pub(super) fn would(&self, yours: Option<String>, ours: &str) -> State {
        would(yours, ours, &self.started_again())
    }

    /// Every service started again, as a report names them.
    fn started_again(&self) -> String {
        match &self.rehearsal {
            Some(rehearsal) => format!("{} and {rehearsal}", self.upstream),
            None => self.upstream.clone(),
        }
    }

    /// What `applied` comes to: written and in force, or in force once the upstream
    /// started again, said as such.
    pub(super) async fn taken_up(&self, ctx: &Ctx, applied: Result<Applied, Failure>) -> State {
        match applied {
            Ok(Applied::Now) => State::Wired,
            Ok(Applied::OnRestart) => match self.restarted_said(ctx).await {
                Ok(left) => State::Restarted {
                    service: if left.is_some() {
                        self.upstream.clone()
                    } else {
                        self.started_again()
                    },
                    left,
                },
                Err(why) => State::Failed {
                    detail: format!(
                        "{} takes it up only once it starts again, and starting it again \
                         failed: {why}",
                        self.upstream
                    ),
                },
            },
            Err(failure) => crate::seed::unreached(&failure),
        }
    }

    /// The upstream started again as [`Self::restarted`] does it, said by name before it
    /// stops, with how many downloads that interrupts.
    async fn restarted_said(&self, ctx: &Ctx) -> Result<Option<String>, String> {
        let again = format!("{} starts again to take up what changed", self.upstream);
        let upstream = std::slice::from_ref(&self.upstream);
        crate::app::engine::said_interrupting(ctx, &again, upstream).await;
        self.restarted(ctx, Chooser::Naming).await
    }

    /// The upstream started again where the one gate passes it as `chooser` chose it, and
    /// its rehearsal sibling where the gate passes a restart a seed names, each journalled
    /// first, its adapter then waited on until it says the upstream answers: the sibling
    /// the gate holds back, left as it is, and why; nothing where none was left.
    ///
    /// # Errors
    ///
    /// Why not, where either was refused for anything but the sibling being held back, or
    /// could not be started again.
    pub(super) async fn restarted(
        &self,
        ctx: &Ctx,
        chooser: Chooser,
    ) -> Result<Option<String>, String> {
        let (sibling, left) = match &self.rehearsal {
            None => (None, None),
            Some(rehearsal) => {
                let restart = Action::Restart(vec![rehearsal.clone()]);
                match crate::app::engine::admitted(ctx, &restart, None, Chooser::Naming) {
                    Ok(()) => (Some(rehearsal), None),
                    Err(refused) if crate::app::engine::holds(&refused) => (
                        None,
                        Some(format!(
                            "{rehearsal} was left as it is: {}",
                            refused.summary
                        )),
                    ),
                    Err(refused) => return Err(refused.summary),
                }
            }
        };
        restart_as(ctx, &self.upstream, chooser).await?;
        if let Some(rehearsal) = sibling {
            restart(ctx, rehearsal).await?;
        }
        answering(ctx, &self.adapter).await;
        Ok(left)
    }
}

/// [`Restarting::away`], of `services`.
pub(super) async fn away(ctx: &Ctx, services: &[String]) -> Option<String> {
    crate::app::engine::grounded::over(ctx, services)
        .await
        .err()
        .map(|refused| format!("nothing was changed: {}", refused.summary))
}

/// What a rehearsal of writing `ours` over `yours` says, where `upstream` takes it up only
/// once it starts again where its adapter answers so.
pub(super) fn would(yours: Option<String>, ours: &str, upstream: &str) -> State {
    State::WouldWire {
        yours,
        ours: Some(format!("{ours}, and {upstream} may restart to take it up")),
    }
}

/// `adapter` waited on, within a restart's patience and the bound `ctx` is held to, until it
/// says its upstream answers.
pub(crate) async fn answering(ctx: &Ctx, adapter: &Contracted) {
    let answers = |ready: &Result<bool, _>| matches!(ready, Ok(true));
    let unasked = Some(Ok(false));
    let _ = ctx
        .until(
            crate::patience::RESTART,
            unasked,
            || adapter.ready(),
            answers,
        )
        .await;
}

/// `kind`, the `what` of `target`, written down before it is made.
pub(super) fn journalled(ctx: &Ctx, target: &str, kind: Kind, what: &str) -> Result<(), String> {
    let paths = crate::app::targets::layout(ctx)
        .ok_or_else(|| format!("there is nowhere to journal the {what}"))?;
    let change = Change {
        at: ctx.stamp(),
        operation: crate::seed::OPERATION.to_owned(),
        target: target.to_owned(),
        kind,
    };
    crate::app::recover::journalled(&paths.journal(), &[change])
        .map_err(|failure| format!("the {what} could not be journalled: {failure}"))
}

/// Start the service `id` of the stack written to disk again, journalled first, where the
/// one gate passes a restart a seed names.
pub(super) async fn restart(ctx: &Ctx, id: &str) -> Result<(), String> {
    restart_as(ctx, id, Chooser::Naming).await
}

/// Start the service `id` of the stack written to disk again, journalled first, where the
/// one gate passes it as `chooser` chose it.
async fn restart_as(ctx: &Ctx, id: &str, chooser: Chooser) -> Result<(), String> {
    let (profile, stack) = ctx
        .stack
        .checked_manifest(ctx.today())
        .ok()
        .zip(crate::app::plugins::read(ctx).ok())
        .and_then(|(manifest, register)| {
            crate::project::profile_of(&manifest, register.installed(), id)
        })
        .zip(crate::app::project::directory(ctx))
        .ok_or_else(|| format!("{id} is not a service of the stack written to disk"))?;
    crate::app::engine::grounded::over(ctx, &[id.to_owned()])
        .await
        .map_err(|refused| refused.summary)?;
    crate::app::project::unlinked(ctx, &[id.to_owned()]).map_err(|refused| refused.summary)?;
    crate::app::engine::admitted(ctx, &Action::Restart(vec![id.to_owned()]), None, chooser)
        .map_err(|refused| refused.summary)?;
    journalled(
        ctx,
        id,
        Kind::Restarted {
            service: id.to_owned(),
        },
        "restart",
    )?;
    crate::app::project::created_anew(ctx, &[id.to_owned()])
        .await
        .map_err(|refused| refused.summary)?;
    let command = build(
        &Plan::one(id, &profile),
        &ctx.settings,
        &stack,
        &Action::Restart(vec![id.to_owned()]),
        ctx.environment,
    );
    let ran = crate::app::engine::launching::Launch::of(ctx, &[id.to_owned()])
        .run(&command)
        .await
        .and_then(crate::app::engine::launching::Launched::whole)
        .map_err(|refused| refused.summary)?
        .map_err(|failure| failure.to_string())?;
    if ran.succeeded() {
        crate::app::project::behind::rejoined(ctx, &[id.to_owned()]).await;
        Ok(())
    } else {
        Err(crate::text::plain(ran.stderr.trim()))
    }
}

#[cfg(test)]
mod tests;
