//! An update of a plugin a restart cut off, put back before anything starts: where it cannot
//! be, what the start leaves out for it and what is said of that.

use std::time::Duration;

use crate::app::plugins::aside::{unmended, Unmended};
use crate::app::Ctx;
use crate::error::Problem;

/// Put back an update of a plugin that was cut off, trying again while there is budget left:
/// each plugin it could not be done for on the last try.
///
/// # Errors
///
/// Where another act still held the stack on the last try.
pub(super) async fn left(
    ctx: &Ctx,
    tries: u32,
    between: Duration,
) -> Result<Vec<Unmended>, Box<Problem>> {
    for _ in 1..tries {
        if unmended(ctx).await.is_ok_and(|left| left.is_empty()) {
            return Ok(Vec::new());
        }
        tokio::time::sleep(between).await;
    }
    unmended(ctx).await
}

/// Each service of `left`, which the start leaves out.
pub(super) fn services(left: &[Unmended]) -> Vec<String> {
    left.iter().flat_map(|one| one.services.clone()).collect()
}

/// What a boot says of `left`, where it holds any.
pub(super) fn said(left: &[Unmended]) -> Option<String> {
    let each: Vec<&str> = left.iter().map(|one| one.why.summary.as_str()).collect();
    (!each.is_empty()).then(|| {
        format!(
            "{}, so {} and what runs through it did not start; lemonfiber up tries again, or says \
             what stands in the way",
            each.join("; "),
            services(left).join(", ")
        )
    })
}

/// What a plugin left half-way costs while it is.
pub(super) const COSTS: &str =
    "the rest of the stack is back, and what the plugin gives it stays away until its update is \
     put back";
