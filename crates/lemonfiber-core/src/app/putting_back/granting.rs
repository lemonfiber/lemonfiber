//! Putting back a run that gave a plugin a grant or ended one, which writes the record of what is
//! installed.

use super::{laid_out, named, Containers, Reversal, OPERATION};
use crate::app::Ctx;
use crate::error::Problem;
use crate::instant::Instant;
use crate::journal::Kind;

/// Put back the run stamped `at`, holding the stack where it gave a plugin a grant or ended one.
///
/// # Errors
///
/// As [`super::undo`], and where another act holds the stack longer than this waits.
pub(super) async fn one_run(ctx: &Ctx, at: Instant) -> Result<Reversal, Box<Problem>> {
    let act = Box::pin(named(ctx, at, Containers::Standing));
    if is_granting(ctx, at)? {
        return crate::app::plugins::while_held(ctx, OPERATION, act).await;
    }
    act.await
}

/// Whether the run stamped `at` gave a plugin a grant or ended one, which undoing it writes into
/// the record of what is installed.
///
/// # Errors
///
/// Where there is nowhere to look for the record, or it cannot be read.
fn is_granting(ctx: &Ctx, at: Instant) -> Result<bool, Box<Problem>> {
    let (paths, _) = laid_out(ctx)?;
    let journal = crate::app::recover::journal_at(&paths.journal())?;
    let mut run = journal.changes().iter().filter(|change| change.at == at);
    Ok(run.any(|change| matches!(change.kind, Kind::Granted { .. })))
}
