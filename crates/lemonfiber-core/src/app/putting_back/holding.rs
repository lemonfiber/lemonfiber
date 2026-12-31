//! A run put back with the stack held, and nothing that reads what it writes running meanwhile.

use super::{deleting, laid_out, named, reversing, running, Agreed, Containers, Reversal};
use super::{judged, operation_at, together, OPERATION};
use crate::app::engine::{claimed, released};
use crate::app::scheduled::rested;
use crate::app::Ctx;
use crate::error::{Diagnose as _, Problem};
use crate::instant::Instant;
use crate::journal::Change;

/// What an offer that deletes no file is answered as.
const NOTHING: &str = "none";

/// [`named`] over a plugin whose containers stand, holding the stack, with every run-and-exit
/// service whose files it writes kept from running until it is done. Whoever has not `agreed`
/// yet to the files it deletes is asked before the stack is held.
///
/// # Errors
///
/// As [`super::undo`], and where another operation holds the stack, or a run is still going,
/// longer than this waits.
pub(super) async fn held(
    ctx: &Ctx,
    at: Instant,
    agreed: &Agreed,
) -> Result<Reversal, Box<Problem>> {
    let asked = if *agreed == Agreed::Unasked && !ctx.dry_run {
        Some(Box::pin(asked(ctx, at)).await?)
    } else {
        None
    };
    let agreed = asked.as_ref().unwrap_or(agreed);
    let claim = claimed(ctx, OPERATION).await?;
    let undone = Box::pin(async {
        let now = ctx.as_it_stands(false).await?;
        let now = claim.working(&now);
        let owners = written_at(&now, at)?;
        let _rested = rested(&now, &claim, OPERATION, Some(&owners)).await?;
        named(&now, at, Containers::Standing, agreed).await
    })
    .await;
    released(claim).await;
    undone
}

/// The yes of whoever is present to the files putting back the run stamped `at` deletes, by
/// the offer that names them, so files that come to be there while the stack is waited for are
/// not deleted on it.
///
/// # Errors
///
/// What refuses the run before anything is put back, and where nobody says yes.
async fn asked(ctx: &Ctx, at: Instant) -> Result<Agreed, Box<Problem>> {
    let (paths, _) = laid_out(ctx)?;
    let journal = crate::app::recover::journal_at(&paths.journal())
        .map_err(|failure| Box::new(failure.problem()))?;
    let changes = journal.changes();
    let operation = super::moved_at(changes, at).map_or_else(|| operation_at(changes, at), Ok)?;
    let run = together(changes, &operation, at);
    let at = at.to_string();
    judged(ctx, changes, &run, &at)?;
    let undos = reversing(&run);
    if running::starts(&undos) {
        let starting = crate::stack::compose::Action::Start(Vec::new());
        crate::app::engine::grounded::grounded(ctx, &starting).await?;
    }
    let deletes = deleting::read(ctx, &undos).await;
    deleting::allowed(ctx, &at, &Agreed::Unasked, &deletes)?;
    let offer = deleting::offer(&at, &deletes).unwrap_or_else(|| NOTHING.to_owned());
    Ok(Agreed::Offer(offer))
}

/// Every service that reads a file the run stamped `at` wrote.
///
/// # Errors
///
/// Where there is nowhere to look for the record, or it cannot be read.
fn written_at(ctx: &Ctx, at: Instant) -> Result<Vec<String>, Box<Problem>> {
    let (paths, _) = laid_out(ctx)?;
    let journal = crate::app::recover::journal_at(&paths.journal())
        .map_err(|failure| Box::new(failure.problem()))?;
    let run: Vec<&Change> = journal
        .changes()
        .iter()
        .filter(|change| change.at == at)
        .collect();
    Ok(crate::app::recover::written_for(ctx, &run, None))
}
