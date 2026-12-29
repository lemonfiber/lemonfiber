//! How many connections the last wiring of the stack left to be made, kept so a later
//! start says so.

use serde::{Deserialize, Serialize};

use crate::app::Ctx;
use crate::config::paths::UNCONNECTED as RECORD;
use crate::error::Problem;
use crate::seed::Report;
use crate::PRODUCT;

/// What the last wiring left.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Record {
    /// How many connections were left to be made.
    connections: usize,
}

/// Wire the stack as [`super::seed`] does, and keep how many connections are left to be made
/// for a later start to say. What the last restore owes is settled by it for what ran.
///
/// # Errors
///
/// What [`super::seed`] refuses.
pub(crate) async fn seeded(ctx: &Ctx, adopt: bool) -> Result<Report, Box<Problem>> {
    let report = Box::pin(super::seed(ctx, adopt)).await?;
    kept(ctx, &report);
    crate::app::restore::owing::wired(ctx, &report).await;
    Ok(report)
}

/// Keep how many connections `report` leaves to be made, where that changed and the pass
/// was not a rehearsal.
fn kept(ctx: &Ctx, report: &Report) {
    let left = Record {
        connections: report.outstanding().len(),
    };
    let before: Record = crate::app::record::beside(ctx, RECORD);
    if !report.rehearsed && left != before {
        crate::app::record::keep_beside(ctx, RECORD, &left);
    }
}

/// Say that the last wiring left connections to be made, and the command that makes them.
pub(crate) async fn said(ctx: &Ctx) {
    let Record { connections } = crate::app::record::beside(ctx, RECORD);
    if let Some(line) = line(connections) {
        ctx.narrator.say(&line).await;
    }
}

/// The line for `connections` left to be made, or nothing where there are none.
fn line(connections: usize) -> Option<String> {
    let left = match connections {
        0 => return None,
        1 => "1 connection between the services is".to_owned(),
        many => format!("{many} connections between the services are"),
    };
    Some(format!(
        "{left} still to be made — run {PRODUCT} seed to make what is left"
    ))
}

#[cfg(test)]
mod tests;
