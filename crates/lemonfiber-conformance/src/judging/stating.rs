//! What a manifest says of whether each operation is offered, held to what the recordings show.

use std::collections::BTreeSet;

use lemonfiber_contract::Offers;

use super::{Owed, Read};

/// Why an answer to an operation the manifest does not say is offered is refused.
pub(super) const UNOFFERED: &str = "answered an operation the manifest does not say it offers";

/// Why a refusal of an operation the manifest says is offered is refused, where no recording
/// of it is anything else.
pub(super) const REFUSED: &str =
    "answered that it does not offer an operation the manifest says it offers, \
     and no recording of it answers otherwise";

/// Why an answer to an operation the manifest says no recording shows is refused.
pub(super) const SHOWN: &str =
    "answered an operation the manifest says no recording shows answered";

/// What an adapter's manifest says of whether it offers one operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stated {
    /// Nothing: the manifest says nothing of what the adapter offers.
    Nothing,
    /// That it does not offer it, which leaving it out says.
    Unoffered,
    /// That it offers it.
    Offered,
    /// That it offers it and no recording shows it answered.
    Unshown {
        /// Why none does.
        why: String,
    },
}

impl Stated {
    /// What `offers` says of `operation` of `contract`.
    pub(super) fn of(offers: &Offers, contract: &str, operation: &str) -> Self {
        if offers.is_empty() {
            return Self::Nothing;
        }
        let Some(offered) = offers
            .get(contract)
            .filter(|offered| offered.operations.contains(operation))
        else {
            return Self::Unoffered;
        };
        offered
            .unshown
            .get(operation)
            .map_or(Self::Offered, |why| Self::Unshown { why: why.clone() })
    }

    /// Why an answer that is not a refusal to offer the operation is outside it, where it is.
    pub(super) const fn against_an_answer(&self) -> Option<&'static str> {
        match self {
            Self::Nothing | Self::Offered => None,
            Self::Unoffered => Some(UNOFFERED),
            Self::Unshown { .. } => Some(SHOWN),
        }
    }
}

/// Of each case in `owed`, whether its recording in `read` refuses an operation its manifest
/// says is offered, and no case of that operation answers it.
pub(super) fn offered_and_refused(owed: &[Owed<'_>], read: &[Read]) -> Vec<bool> {
    let asked = |one: &Owed<'_>| {
        (
            one.service.clone(),
            one.contract.clone(),
            one.case.operation.name,
        )
    };
    let answered: BTreeSet<_> = owed
        .iter()
        .zip(read)
        .filter(|(_, read)| read.answers == Some(true))
        .map(|(one, _)| asked(one))
        .collect();
    owed.iter()
        .zip(read)
        .map(|(one, read)| {
            one.stated == Stated::Offered
                && read.answers == Some(false)
                && !answered.contains(&asked(one))
        })
        .collect()
}
