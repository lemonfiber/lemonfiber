//! What is kept of each automation beside the configuration, and the proof it holds.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::app::Ctx;
use crate::error::Problem;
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

impl Came {
    /// The same, without any credential what was asked may have put in its words.
    pub(crate) fn withheld(self) -> Self {
        match self {
            Self::Working => Self::Working,
            Self::Unproven { why } => Self::Unproven {
                why: crate::ports::service::told(&why),
            },
            Self::Unknown { why } => Self::Unknown {
                why: crate::ports::service::told(&why),
            },
        }
    }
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
    let _ = amended_beside(ctx, name, change);
}

/// The same, or why it could not be kept.
///
/// # Errors
///
/// Where there is nowhere to keep it, or it cannot be written.
pub(crate) fn amended_beside<T: Default + Serialize + DeserializeOwned>(
    ctx: &Ctx,
    name: &str,
    change: impl FnOnce(&mut T),
) -> Result<(), Box<Problem>> {
    if ctx.dry_run {
        return Ok(());
    }
    let mut kept = beside(ctx, name);
    change(&mut kept);
    let at = crate::app::targets::beside_env(ctx, name);
    crate::app::record::keep(at.as_deref(), &kept)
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

/// What was read as `came`, or nothing with `what` it was of and why kept in `unread`.
pub(super) fn or_unread<T: Default>(
    came: Result<T, crate::ports::service::Failure>,
    what: &str,
    unread: &mut Vec<String>,
) -> T {
    came.unwrap_or_else(|why| {
        unread.push(format!("{what}: {why}"));
        T::default()
    })
}
