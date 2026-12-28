//! A run put back with the stack held, and nothing that reads what it writes running meanwhile.

use super::{laid_out, named, Containers, Reversal, OPERATION};
use crate::app::engine::{claimed, released};
use crate::app::scheduled::rested;
use crate::app::Ctx;
use crate::error::{Diagnose as _, Problem};
use crate::instant::Instant;
use crate::journal::Change;

/// [`named`] over a plugin whose containers stand, holding the stack, with every run-and-exit
/// service whose files it writes kept from running until it is done.
///
/// # Errors
///
/// As [`super::undo`], and where another operation holds the stack, or a run is still going, longer
/// than this waits.
pub(super) async fn held(ctx: &Ctx, at: Instant) -> Result<Reversal, Box<Problem>> {
    let claim = claimed(ctx, OPERATION).await?;
    let undone = Box::pin(async {
        let now = ctx.as_it_stands(false).await?.holding(&claim);
        let owners = written_at(&now, at)?;
        let _rested = rested(&now, &claim, OPERATION, Some(&owners)).await?;
        named(&now, at, Containers::Standing).await
    })
    .await;
    released(claim).await;
    undone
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
