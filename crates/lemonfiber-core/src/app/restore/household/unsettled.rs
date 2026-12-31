//! Why the household does not reach the accounts a restore brought back yet.

use super::administrator::Unrighted;
use crate::app::staying::alone::{Stuck, Unkept};

/// Why the household does not reach the restored accounts yet.
pub(super) enum Unsettled {
    /// Whoever left could not be kept out of them.
    Somebody(String),
    /// These accounts of them could not be.
    Accounts(Vec<Stuck>),
    /// Whoever administers the media server with them has lost the password they had.
    Unlocked(String),
    /// Lemonfiber's own account opens without a password and could not be given one.
    Bare {
        /// Why it could not be.
        why: String,
        /// The setting the password it is to have is kept under.
        held_as: String,
    },
}

impl From<String> for Unsettled {
    fn from(why: String) -> Self {
        Self::Somebody(why)
    }
}

impl From<Unkept> for Unsettled {
    fn from(why: Unkept) -> Self {
        match why {
            Unkept::Somebody(why) => Self::Somebody(why),
            Unkept::Accounts(stuck) => Self::Accounts(stuck),
            Unkept::Lasting(why) => Self::Unlocked(why),
        }
    }
}

impl From<Unrighted> for Unsettled {
    fn from(why: Unrighted) -> Self {
        match why {
            Unrighted::Shut(why) => Self::Somebody(why),
            Unrighted::Open { why, held_as } => Self::Bare { why, held_as },
        }
    }
}

/// Whether one of `stuck` could not be kept out while they administer the media server.
pub(super) fn is_ruled(stuck: &[Stuck]) -> bool {
    stuck.iter().any(|one| one.is_administrator)
}

#[cfg(test)]
mod tests;
