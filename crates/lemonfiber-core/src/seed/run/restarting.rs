//! An upstream started again to take up what its adapter applied, and its rehearsal sibling
//! with it, each journalled as a restart of that service, its adapter asked nothing else
//! until it says the upstream answers.

use lemonfiber_contract::Contracted;

use super::Ctx;
use crate::app::engine::Chooser;
use crate::journal::{Change, Kind};
use crate::ports::service::{Applied, Failure};
use crate::seed::State;
use crate::stack::closure::Plan;
use crate::stack::compose::{build, Action};
use crate::wiring::{Filler, Fillers};

pub(super) mod owed;

/// Something being applied through an adapter, and how the upstream takes it up.
pub(super) type Applying<'a> =
    std::pin::Pin<Box<dyn std::future::Future<Output = Result<Applied, Failure>> + Send + 'a>>;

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

    /// Whether the upstream was handed something it has not started again to read.
    pub(super) fn owes(&self, ctx: &Ctx) -> bool {
        owed::owes(ctx, &self.upstream)
    }

    /// What `apply` comes to once it is made, as [`Self::taken_up`] says it, the restart it
    /// may need noted first and let go of once it came through. An upstream that already owed
    /// one is started again whatever `apply` answers.
    pub(super) async fn applying(&self, ctx: &Ctx, apply: Applying<'_>) -> State {
        match owed::noted(ctx, &self.upstream) {
            Ok(owed) => self.applied(ctx, owed, apply.await).await,
            Err(unnoted) => unnoted,
        }
    }

    /// What `applied` comes to, as [`Self::applying`] says it, the upstream having `owed` a
    /// restart before it.
    async fn applied(&self, ctx: &Ctx, owed: bool, applied: Result<Applied, Failure>) -> State {
        let applied = applied.map(|applied| if owed { Applied::OnRestart } else { applied });
        let state = self.taken_up(ctx, applied).await;
        if matches!(state, State::Wired | State::Restarted { .. }) {
            owed::settled(ctx, &self.upstream);
        }
        state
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

    /// The rehearsal sibling started again where the gate passes a restart a seed names, and
    /// then the upstream where the one gate passes it as `chooser` chose it, each journalled
    /// first, its adapter then waited on until it says the upstream answers: the sibling
    /// the gate holds back, left as it is, and why; nothing where none was left. The upstream
    /// starts last, so one running with what was applied leaves no restart of either owed.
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
        if let Some(rehearsal) = sibling {
            let upstream = Action::Restart(vec![self.upstream.clone()]);
            crate::app::engine::admitted(ctx, &upstream, None, chooser)
                .map_err(|refused| refused.summary)?;
            restart(ctx, rehearsal).await?;
        }
        restart_as(ctx, &self.upstream, chooser).await?;
        answering(&self.adapter).await;
        Ok(left)
    }
}

/// What a rehearsal of writing `ours` over `yours` says, where `upstream` takes it up only
/// once it starts again where its adapter answers so.
pub(super) fn would(yours: Option<String>, ours: &str, upstream: &str) -> State {
    State::WouldWire {
        yours,
        ours: Some(format!("{ours}, and {upstream} may restart to take it up")),
    }
}

/// `adapter` waited on, within a restart's patience, until it says its upstream answers.
pub(crate) async fn answering(adapter: &Contracted) {
    let _ = crate::patience::RESTART
        .until(|| adapter.ready(), |ready| matches!(ready, Ok(true)))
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
    let ran = ctx
        .seams
        .runner
        .run(&command)
        .await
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
