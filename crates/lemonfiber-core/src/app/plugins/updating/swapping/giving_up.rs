//! The stack's own services an undo puts older data back of, stopped before that data is
//! kept and started again where the undo does not go on.

use std::path::Path;

use super::super::super::aside::{self, Returning};
use super::super::super::going_back::cannot;
use super::super::super::proving;
use super::closed::opened;
use crate::app::Ctx;
use crate::error::Problem;
use crate::plugin::Installed;
use crate::stack::compose::Action;

/// What the stack runs itself in whose place the version that comes back stands.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct GivenUp {
    /// Each such service, whose data is kept.
    pub(super) taken: Vec<String>,
    /// Each of them that ran and was stopped for it.
    ran: Vec<String>,
}

/// Stop each service the stack runs itself in whose place the version `returning` holds stands,
/// `was` having none of it. One nobody can tell runs or not is stopped too.
///
/// # Errors
///
/// Where one could not be stopped, with what ran started again and what the undo began to keep
/// let go of.
pub(super) async fn given_up(
    ctx: &Ctx,
    stack: &Path,
    (was, returning): (&Installed, Option<&Returning<'_>>),
) -> Result<GivenUp, Box<Problem>> {
    let taken = returning.map_or_else(Vec::new, |returning| aside::taken_back(was, returning));
    let running = crate::settings::running(ctx, &taken).await;
    let ran = running.unwrap_or_else(|_| taken.clone());
    let up = GivenUp { taken, ran };
    if up.ran.is_empty() {
        return Ok(up);
    }
    let Err(why) = proving::as_it_lies(ctx, stack, &up.ran, Action::Stop).await else {
        return Ok(up);
    };
    aside::dropped(ctx, &was.plugin);
    given_again(ctx, &up).await;
    Err(cannot(
        &was.plugin,
        &format!(
            "The version before it stands in place of the stack's own {}, which could not be \
             stopped: {why}",
            up.ran.join(" and ")
        ),
        "Fix what stands in the way, then undo the update again",
    ))
}

/// Start each service `up` stopped again, saying what does not start.
pub(super) async fn given_again(ctx: &Ctx, up: &GivenUp) {
    if let Some(unrisen) = opened(ctx, &up.ran).await {
        ctx.narrator.say(&unrisen).await;
    }
}

#[cfg(test)]
mod tests;
