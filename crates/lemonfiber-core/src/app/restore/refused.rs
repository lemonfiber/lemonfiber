//! A restore that was refused, and whether it had overwritten anything by then.

use super::refusals::{corrupt, left_behind, not_restored, unsafe_entry, unstaged};
use super::reviving::{amended, Landed};
use super::settled::Settled;
use super::{forgetting, Report};
use crate::archive::Fault;
use crate::error::Problem;

/// A restore refused, and whether anything had been moved over what it restores by then.
pub(super) struct Refused {
    pub(super) problem: Box<Problem>,
    pub(super) overwrote: bool,
}

impl From<Box<Problem>> for Refused {
    fn from(problem: Box<Problem>) -> Self {
        Self {
            problem,
            overwrote: false,
        }
    }
}

impl Refused {
    /// This refusal, saying what became of the keys, as `landed` has it, where something had been
    /// overwritten.
    pub(super) fn keyed(self, landed: &Result<Landed, Box<Problem>>) -> Self {
        if !self.overwrote {
            return self;
        }
        Self {
            problem: amended(self.problem, landed),
            ..self
        }
    }

    /// The refusal `problem` of a restore that put everything back as `report` says.
    pub(super) fn overwriting(problem: Box<Problem>, report: &Report) -> Self {
        let landed = Ok(Landed {
            claims: report.claims_revoked.clone(),
            settled: Settled {
                keys: report.core_keys.clone(),
                unread: report.core_keys_unread.clone(),
            },
            ..Landed::default()
        });
        Self {
            problem: amended(problem, &landed),
            overwrote: true,
        }
    }

    /// What `landed` left, or the refusal of a restore that put everything back where its keys
    /// could not be settled, or what it revoked could not be journaled.
    pub(super) fn settled(landed: Result<Landed, Box<Problem>>) -> Result<Landed, Self> {
        let why = match &landed {
            Err(why) => why.clone(),
            Ok(Landed {
                unjournaled: Some(why),
                ..
            }) => why.clone(),
            Ok(_) => return landed.map_err(Self::from),
        };
        Err(Self {
            problem: amended(why, &landed),
            overwrote: true,
        })
    }
}

/// The refusal for an unpacking that failed with `fault`, having written back the record
/// `forgot` wrote over where nothing had been moved.
pub(super) fn unlanded(fault: &Fault, forgot: &forgetting::Forgot) -> Refused {
    if fault.committed {
        return Refused {
            problem: Box::new(not_restored(fault)),
            overwrote: true,
        };
    }
    let problem = match forgot.undone() {
        Err(unrestored) => unrestored,
        Ok(()) if fault.refused.is_some() => Box::new(unsafe_entry(fault)),
        Ok(()) if fault.left.is_some() => Box::new(left_behind(fault)),
        Ok(()) if fault.writing => Box::new(unstaged(fault)),
        Ok(()) => Box::new(corrupt(fault)),
    };
    problem.into()
}
