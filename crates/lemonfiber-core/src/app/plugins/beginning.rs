//! What every seed and every start does before anything else: each install that was cut off
//! stopped, and each code that no longer holds dropped.

use crate::app::Ctx;
use crate::error::Problem;
use crate::seed::Wiring;

/// Each install that was cut off stopped and each code entered that no longer holds dropped,
/// each stop said, and each code that could not be dropped. Nothing on a rehearsal.
///
/// # Errors
///
/// Where an install that was cut off could not be told or stopped.
pub(crate) async fn begun(ctx: &Ctx) -> Result<Vec<Wiring>, Box<Problem>> {
    let mut said = super::cut_off::stopped(ctx).await?;
    said.extend(crate::seed::run::owning::lapsed(ctx));
    Ok(said)
}
