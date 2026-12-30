//! The connected server coming in the place of the one lemonfiber runs, as far as the filler
//! and the record go.

use super::{recorded, Candidate, Connected};
use crate::app::targets::connected::still;
use crate::app::{record, targets, Ctx};
use crate::config::paths::CONNECTED;
use crate::connecting::refusing;
use crate::error::Problem;

/// Refuse where a server is connected already, or one was left and the server lemonfiber runs
/// does not answer in its place yet.
///
/// # Errors
///
/// The refusal, and where the record cannot be read.
pub(super) fn refused_beside_another(ctx: &Ctx, candidate: &Candidate) -> Result<(), Box<Problem>> {
    match recorded(ctx)? {
        Some(connected) if connected.returning => {
            Err(Box::new(refusing::not_back(candidate.server.name())))
        }
        Some(connected) => Err(Box::new(refusing::already(&connected.server.name))),
        None => Ok(()),
    }
}

/// Take from the filler what it signs in to lemonfiber's own server with, and write down
/// `record`. The connection is held still meanwhile, so nothing is handed to the filler
/// between the two, and cut off there it holds nothing.
///
/// # Errors
///
/// Why not, which leaves nothing written down.
pub(super) fn taken_over(
    ctx: &Ctx,
    candidate: &Candidate,
    record: &Connected,
) -> Result<(), Box<Problem>> {
    let unwritten = |why: String| candidate.unwritten(&why);
    let _still = still(ctx).map_err(unwritten)?;
    refused_beside_another(ctx, candidate)?;
    candidate
        .server
        .withhold_upstream(ctx, &record.server.id)
        .map_err(unwritten)?;
    record::keep(
        targets::beside_env(ctx, CONNECTED).as_deref(),
        &Some(record.clone()),
    )
}
