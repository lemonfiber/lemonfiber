//! The one gate, for the starts and restarts lemonfiber builds without composing a form:
//! an install or update starting its plugin's services, and a seed or a claim starting an
//! upstream again.

use super::gate::{Chooser, gated};
use crate::app::Ctx;
use crate::error::{Diagnose, Problem};
use crate::plugin::Installed;
use crate::stack::compose::Action;

/// Nothing where `action`, as `chooser` chose it, runs by name no service the project this
/// machine writes now holds back for a reason `chooser` may not pass, `installing` standing
/// in that project for any record of its plugin.
///
/// # Errors
///
/// The refusal for the first service it names that is held back, or why the stack or the
/// record of what is installed could not be read.
pub(crate) fn admitted(
    ctx: &Ctx,
    action: &Action,
    installing: Option<&Installed>,
    chooser: Chooser,
) -> Result<(), Box<Problem>> {
    let manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|err| Box::new(err.problem()))?;
    let register = crate::app::plugins::read(ctx)?;
    let installed: Vec<Installed> = register
        .installed()
        .iter()
        .filter(|one| installing.is_none_or(|would| would.plugin != one.plugin))
        .chain(installing)
        .cloned()
        .collect();
    let project = crate::app::project::current(ctx, &manifest, &installed);
    gated(action, &project, chooser, &ctx.given_up, || {
        crate::settings::run::waiting(ctx, &manifest, &installed)
    })
}
