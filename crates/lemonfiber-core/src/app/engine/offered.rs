//! The offer a restart answers, and the refusal of one that has moved.
//!
//! A restart is called by a program on a schedule as well as after asking somebody, so
//! a restart carrying no offer acts as it always has. One carrying the offer its
//! rehearsal made is carried out against the services that offer named, or refused:
//! a restart rehearsed against one set of services is never carried out against
//! another.

use super::{lock, worked, InstallsAgreed};
use crate::agreement::over;
use crate::app::{Ctx, Outcome, Restarting};
use crate::docker::Condition;
use crate::error::codes::life::RESTART_MOVED;
use crate::error::{Problem, Remedy, State};
use crate::model::LifecycleReport;
use crate::stack::compose::Action;

/// Restart what the forms hold, or the services named within them, answering the offer
/// its rehearsal made where the restart carries one back.
///
/// # Errors
///
/// What [`answering`] returns.
pub(crate) async fn restarted(ctx: &Ctx, restart: Restarting) -> Result<Outcome, Box<Problem>> {
    let Restarting {
        forms,
        services,
        offer,
    } = restart;
    answering(
        ctx,
        &forms,
        &Action::Restart(services),
        offer.as_deref(),
        &[],
        false,
    )
    .await
    .map(Outcome::from)
}

/// Bring forms up, answering what the start offers to install with `offer`, and say where
/// the last wiring of the stack left connections to be made.
///
/// # Errors
///
/// What [`answering`] returns.
pub(crate) async fn up(
    ctx: &Ctx,
    forms: &[String],
    agreed: Option<InstallsAgreed>,
) -> Result<Outcome, Box<Problem>> {
    let (offer, approved) = super::installing::answering(agreed.as_ref());
    let report = answering(ctx, forms, &Action::Up, offer, approved, false).await?;
    if report
        .condition
        .is_some_and(|condition| condition != Condition::Inactive)
    {
        crate::seed::run::unconnected::said(ctx).await;
    }
    Ok(Outcome::from(report))
}

/// Switch to forms, answering what the start offers to install with `offer`.
///
/// # Errors
///
/// What [`super::switch`] returns.
pub(crate) async fn switched(
    ctx: &Ctx,
    forms: &[String],
    agreed: Option<InstallsAgreed>,
) -> Result<Outcome, Box<Problem>> {
    super::switch(ctx, forms, agreed.as_ref())
        .await
        .map(Outcome::from)
}

/// A lifecycle action, answering the offer a rehearsal of it made where one is carried
/// back: refused, before anything runs, where the offer built now is another.
///
/// Only a restart answers one. Every other action is carried out as without one.
///
/// # Errors
///
/// What [`super::lifecycle`] returns, and the moved offer's refusal.
pub(crate) async fn answering(
    ctx: &Ctx,
    forms: &[String],
    action: &Action,
    offer: Option<&str>,
    approved: &[String],
    leaving_held: bool,
) -> Result<LifecycleReport, Box<Problem>> {
    // Claimed around the whole operation, and given back whether it worked or not —
    // an early return between the two would leave the stack claimed by a run that has
    // already finished, which is the one way this can be worse than no lock at all.
    //
    // The claim is recorded under the Compose verb rather than under the command the
    // surface was given, because that is the word the next run to ask is shown and it
    // has to mean something to somebody who did not type it.
    //
    // An update of a plugin the run waited for may have been cut off, so a start settles it
    // here, but for a start lemonfiber chose itself, which leaves that plugin out.
    let claim = lock::claimed(ctx, action.name()).await?;
    let outcome = async {
        if super::keeps_running(action) && !leaving_held {
            crate::app::plugins::aside::mended_under(ctx, &claim).await?;
        }
        worked(ctx, &claim, forms, action, offer, approved, leaving_held).await
    }
    .await;
    lock::released(claim).await;
    outcome
}

/// A lifecycle action over the whole stack, for an operation that holds it already.
///
/// # Errors
///
/// What [`super::lifecycle`] returns, but for the stack being held.
pub(crate) async fn within(
    ctx: &Ctx,
    claim: &super::Claim,
    action: &Action,
) -> Result<LifecycleReport, Box<Problem>> {
    worked(ctx, claim, &[], action, None, &[], false).await
}

/// Put the offer a restart of `services` answers on its report, refusing an answered one
/// that is not it. Nothing for any other action.
pub(super) fn answered(
    action: &Action,
    (report, services): (&mut LifecycleReport, &[String]),
    offer: Option<&str>,
) -> Result<(), Box<Problem>> {
    if !matches!(action, Action::Restart(_)) {
        return Ok(());
    }
    let standing = restarting(services);
    if let Some(answered) = offer.filter(|answered| *answered != standing) {
        return Err(Box::new(moved(answered, &standing, services)));
    }
    report.offer = Some(standing);
    Ok(())
}

/// The offer a restart of `services` answers: their names, in the order given.
fn restarting(services: &[String]) -> String {
    let named: Vec<&str> = services.iter().map(String::as_str).collect();
    over(&named)
}

/// A restart answering an offer that is not the one standing now.
fn moved(answered: &str, standing: &str, services: &[String]) -> Problem {
    Problem::new(
        RESTART_MOVED,
        "That agreement was given for a different restart",
        format!(
            "It answered {answered}, and a restart now would restart {}, which names {standing}. \
             Nothing was restarted.",
            services.join(", ")
        ),
        Remedy::new("Rehearse the restart again, and answer the offer it gives now"),
    )
    .in_state(State::Guided)
}

#[cfg(test)]
mod tests;
