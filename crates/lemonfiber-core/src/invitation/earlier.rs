//! The record of offers as lemonfiber 0.19.2 wrote it: each offer by its account and nothing
//! around them.
//!
//! An account offered then had no password, so whoever knew its name could sign in. It is
//! read as an [open](Stage::Open) offer that runs out when it always would, and the next
//! write puts the record in the shape this build keeps.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::{Offer, Stage};
use crate::instant::Instant;

/// One offer as 0.19.2 wrote it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Earlier {
    /// When it was offered.
    #[serde(deserialize_with = "crate::instant::kept")]
    offered: Instant,
    /// When it runs out.
    #[serde(deserialize_with = "crate::instant::kept")]
    lapses: Instant,
    /// The hash of the token its decline address carried, which the decline service names a
    /// refusal and a removal by.
    decline: Option<String>,
    /// The hash of the token its join link carried, which opens nothing in this build.
    #[serde(rename = "claim")]
    _claim: Option<String>,
}

impl From<Earlier> for Offer {
    /// The offer as this build keeps it. Who made its account is not in the earlier record, so
    /// it is one that was there: switched off where it runs out, and never removed.
    fn from(earlier: Earlier) -> Self {
        Self {
            offered: earlier.offered,
            lapses: earlier.lapses,
            claim: earlier.decline,
            sealed: None,
            code: false,
            stage: Stage::Open,
            made: false,
        }
    }
}

/// Every offer in `filed`, a record of 0.19.2.
///
/// # Errors
///
/// Where it is not one.
pub(super) fn offers(filed: serde_json::Value) -> serde_json::Result<BTreeMap<String, Offer>> {
    let earlier: BTreeMap<String, Earlier> = serde_json::from_value(filed)?;
    Ok(earlier
        .into_iter()
        .map(|(id, offer)| (id, offer.into()))
        .collect())
}

#[cfg(test)]
mod tests;
