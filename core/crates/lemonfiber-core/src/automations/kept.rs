//! What is kept of each automation beside the configuration, and the proof it holds.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::app::Ctx;
use crate::model::{Proof, ProofState};

/// Why an automation whose proof never ran is not proved.
const NEVER_RAN: &str = "its proof has not run";

/// What one proof came to, and when it ran.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Proved {
    /// When it ran, in whole Unix seconds.
    pub(crate) checked: u64,
    /// What it came to.
    pub(crate) came_to: Came,
}

/// What a proof came to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "kebab-case", deny_unknown_fields)]
pub(crate) enum Came {
    /// It held.
    Working,
    /// It did not hold.
    Unproven {
        /// Which part did not, in the operator's words.
        why: String,
    },
    /// What it reads could not be asked.
    Unknown {
        /// Why, in the operator's words.
        why: String,
    },
}

/// The record `name` keeps, or its default where there is none or it cannot be read.
pub(crate) fn beside<T: Default + DeserializeOwned>(ctx: &Ctx, name: &str) -> T {
    crate::app::record::beside(ctx, name)
}

/// Make `change` to the record `name` keeps: nothing on a rehearsal.
pub(crate) fn amend_beside<T: Default + Serialize + DeserializeOwned>(
    ctx: &Ctx,
    name: &str,
    change: impl FnOnce(&mut T),
) {
    if ctx.dry_run {
        return;
    }
    let mut kept = beside(ctx, name);
    change(&mut kept);
    crate::app::record::keep_beside(ctx, name, &kept);
}

/// The proof `proved` keeps, run against `against`: unproven where it never ran.
pub(crate) fn proof(proved: Option<&Proved>, against: &str) -> Proof {
    let (state, why) = match proved.map(|proved| &proved.came_to) {
        None => (ProofState::Unproven, Some(NEVER_RAN.to_owned())),
        Some(Came::Working) => (ProofState::Working, None),
        Some(Came::Unproven { why }) => (ProofState::Unproven, Some(why.clone())),
        Some(Came::Unknown { why }) => (ProofState::Unknown, Some(why.clone())),
    };
    Proof {
        state,
        checked: proved.map(|proved| proved.checked),
        against: against.to_owned(),
        why,
    }
}
