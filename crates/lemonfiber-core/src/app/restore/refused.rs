//! A restore that was refused, and whether it had overwritten anything by then.

use super::refusals::{corrupt, unsafe_entry, unstaged};
use super::reviving::{amended, Landed};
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

/// The refusal for an archive that was not staged, as `fault` says, with nothing replaced.
pub(super) fn unread(fault: &Fault) -> Box<Problem> {
    Box::new(if fault.refused.is_some() {
        unsafe_entry(fault)
    } else if fault.writing {
        unstaged(fault)
    } else {
        corrupt(fault)
    })
}
