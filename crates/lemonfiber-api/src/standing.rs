//! What this surface composes its routes and its answers from, read through the dispatcher.

use lemonfiber_core::app::standing::StackStanding;
use lemonfiber_core::app::{Command, Ctx, Outcome, Surfacing, dispatch};
use lemonfiber_error::Problem;

/// What this surface composes its routes and its answers from, as `ctx`'s machine stands:
/// nothing standing where the dispatcher answers with anything else.
pub(crate) async fn standing(ctx: &Ctx) -> StackStanding {
    stood(dispatch(Command::Surface(Surfacing::Standing), ctx).await)
}

/// The same, with each action this machine is not set up for.
pub(crate) async fn weighed(ctx: &Ctx) -> StackStanding {
    stood(dispatch(Command::Surface(Surfacing::Weighed), ctx).await)
}

/// What a standing read answered, and nothing standing where it answered anything else.
fn stood(answered: Result<Outcome, Box<Problem>>) -> StackStanding {
    match answered {
        Ok(Outcome::Surfaced(lemonfiber_core::app::surfacing::Answer::Standing(report))) => report,
        _ => StackStanding::default(),
    }
}

#[cfg(test)]
mod tests;
