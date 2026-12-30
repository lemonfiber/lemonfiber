//! Who comes back switched on with a restore, as the operator is asked to say yes to them.

use serde::{Deserialize, Serialize};

use super::{named_out, stays_shut, unagreed, Owed, Phase};
use crate::app::staying::is_own;
use crate::model::{ComesBack, HouseholdRestored};
use crate::ports::service::Member;

/// One who comes back switched on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Back {
    /// The media server's id for their account.
    pub(super) id: String,
    /// The name it has.
    pub(super) name: String,
    /// Whether it administers the media server.
    pub(super) administers: bool,
    /// Whether it is the account lemonfiber signs in with.
    pub(super) is_own: bool,
}

/// Each of `back` as an answer names them, those that administer the media server first.
pub(super) fn coming(back: &[Back]) -> Vec<ComesBack> {
    let (first, then): (Vec<&Back>, Vec<&Back>) = back.iter().partition(|one| one.administers);
    first
        .into_iter()
        .chain(then)
        .map(|one| ComesBack {
            name: one.name.clone(),
            administers: one.administers,
            may_keep_out: may_go(back, one),
        })
        .collect()
}

/// Whether `one` of `back` can be kept out: never lemonfiber's own account, nor the only one of
/// them that administers the media server.
pub(super) fn may_go(back: &[Back], one: &Back) -> bool {
    let mut others = back.iter().filter(|other| other.id != one.id);
    !one.is_own && (!one.administers || others.any(|other| other.administers))
}

impl Owed {
    /// What is said while the operator has not said yes to who comes back; nothing where no yes
    /// is waited for.
    pub(super) fn asking(&self) -> Option<HouseholdRestored> {
        (self.phase == Phase::Asking).then(|| HouseholdRestored {
            household_back: coming(&self.back),
            kept_out: named_out(&self.out),
            role_ended: self.role_ended.clone(),
            ..stays_shut(unagreed(&self.plugin, self.untold.is_some()))
        })
    }
}

impl Back {
    /// `member`, who comes back switched on.
    pub(super) fn of(member: &Member) -> Self {
        Self {
            id: member.id.clone(),
            name: member.name.clone(),
            administers: member.access.administrator,
            is_own: is_own(member),
        }
    }
}
