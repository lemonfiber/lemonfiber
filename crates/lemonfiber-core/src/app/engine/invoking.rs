//! The Compose invocation for an action, built but not run, for the callers that run it
//! themselves: a start of services alone, and an invocation as each chooser chose it.

use super::composing::{compose, Composed};
use super::{before, gate, Renewal};
use crate::app::Ctx;
use crate::error::Problem;
use crate::model::StackEdit;
use crate::stack::compose::Action;

/// Start `services` alone over the project as every start writes it, held to what every
/// start is held to before it runs and first-starting what it starts as every start does;
/// whether Compose started them.
///
/// # Errors
///
/// What writing the project, or the check before a start, refused; `LIFE-18` where it
/// first started a part it could not claim, stopped again where the engine let it.
pub(crate) async fn started_alone(
    ctx: &Ctx,
    services: &[String],
) -> Result<(bool, Vec<crate::model::Unchecked>), Box<Problem>> {
    super::grounded::over(ctx, services).await?;
    let action = Action::Start(services.to_vec());
    let Composed {
        command, renewal, ..
    } = Box::pin(compose(ctx, &[], &action, gate::Chooser::Naming)).await?;
    before(ctx, &action, services)?;
    let held = renewal.carried_out(ctx).await?;
    let launch = super::launching::Launch::of(ctx, services).beside(&held);
    let launched = launch.tried(&command).await?;
    let first = super::first::started(ctx, &held, services).await;
    super::first::refused(&first)?;
    if let Some(lost) = launched.lost {
        return Err(lost);
    }
    Ok((
        matches!(launched.ran, Ok(output) if output.succeeded()),
        first.unchecked,
    ))
}

/// The Compose invocation for `action` over the named forms, and the operator's own
/// edits it left in place while materialising.
///
/// The same prelude every lifecycle command runs, offered to the two callers that
/// need the invocation without the run. An update drives Compose service by service
/// rather than form by form, because it starts each service on its own and waits for
/// that one alone, which is a different wait from the whole-plan one beside it; and a
/// rehearsed watch has to say what it would run at the end of a wait it will never
/// take. Building the invocation a second time would be two accounts of where the
/// stack is and which files were written to get there.
///
/// The services it is aimed at come with it, from the same plan, so a caller that runs
/// it can write down a stop or let go before a start without resolving the forms again.
///
/// # Errors
///
/// Returns the [`Problem`] a surface should render when the stack cannot be read,
/// resolved, or written.
pub(crate) async fn invocation(
    ctx: &Ctx,
    forms: &[String],
    action: &Action,
) -> Result<Invocation, Box<Problem>> {
    invoked(ctx, forms, action, gate::Chooser::Naming).await
}

/// The Compose invocation for `action`, which the act that gives or changes what a service
/// owed a proof reads chose in order to start it and ask that proof: as [`invocation`], but
/// passing what is held back only until a proof owed it holds.
///
/// # Errors
///
/// What [`invocation`] returns.
pub(crate) async fn invocation_proving(
    ctx: &Ctx,
    action: &Action,
) -> Result<Invocation, Box<Problem>> {
    invoked(ctx, &[], action, gate::Chooser::Proving).await
}

/// The Compose invocation for `action` over the named forms, as `chooser` chose it.
async fn invoked(
    ctx: &Ctx,
    forms: &[String],
    action: &Action,
    chooser: gate::Chooser,
) -> Result<Invocation, Box<Problem>> {
    let composed = Box::pin(compose(ctx, forms, action, chooser)).await?;
    Ok(Invocation {
        addressed: composed.addressed,
        command: composed.command,
        stack_edits: composed.stack_edits,
        renewal: composed.renewal,
    })
}

/// A Compose invocation built but not run, with what building it wrote and aimed at.
pub(crate) struct Invocation {
    /// The command to spawn.
    pub command: Vec<String>,
    /// The operator's own edits materialising the stack left in place.
    pub stack_edits: Vec<StackEdit>,
    /// The services the command is aimed at.
    pub addressed: Vec<String>,
    /// What a start takes away before the command runs.
    pub renewal: Renewal,
}
