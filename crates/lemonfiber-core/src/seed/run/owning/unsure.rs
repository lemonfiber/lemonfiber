//! How a part is said whose holder lemonfiber cannot be sure of: one its record says it
//! holds that does not run or could not be checked, and one whose lapsed code could not be dropped.

use super::{connection, theirs, Claimable};
use crate::ports::service::{Failure, Owner};
use crate::seed::{State, Wiring};

/// What a part whose holder could not be checked is said as, after its name.
const UNCHECKED: &str = "could not be checked, so it is left as lemonfiber's record says";

/// Whether `wiring` says a part whose holder could not be checked, left as lemonfiber's
/// record says.
pub(crate) fn said_unchecked(wiring: &Wiring) -> bool {
    matches!(&wiring.state, State::Failed { detail } if detail.contains(UNCHECKED))
}

/// `wiring` of `name`, which lemonfiber's record says it holds, said as a part whose holder
/// could not be checked and that is left as that record says, where it is not settled.
pub(super) fn unchecked(name: &str, wiring: Wiring) -> Wiring {
    let why = match wiring.state {
        State::Failed { detail } => detail,
        State::Skipped { reason } | State::Unmatched { reason } => reason,
        _ => return wiring,
    };
    Wiring::settled(
        connection(name),
        State::Failed {
            detail: format!("who holds {name} {UNCHECKED}, held by lemonfiber: {why}"),
        },
    )
}

/// The part `name`, which lemonfiber's record says it holds and which does not run.
pub(super) fn stopped(name: &str) -> Wiring {
    Wiring::settled(
        connection(name),
        State::NotRunning {
            reason: format!(
                "{name} is not running, so who holds it was not asked. lemonfiber's record says \
                 lemonfiber does, and stays as it is"
            ),
        },
    )
}

/// A part whose lapsed code could not be dropped, as `detail` says: where `owner` says
/// lemonfiber or somebody else holds it, held as it is, the code warned of; failed
/// otherwise.
pub(super) fn unlapsed(
    claimable: Claimable<'_>,
    owner: Option<&Result<Owner, Failure>>,
    detail: String,
) -> Wiring {
    let name = claimable.part.name.as_str();
    let state = match owner {
        Some(Ok(Owner::Ours)) => State::AlreadyWired,
        Some(Ok(Owner::Theirs)) => theirs(claimable),
        _ => return Wiring::settled(connection(name), State::Failed { detail }),
    };
    let mut wiring = Wiring::settled(connection(name), state);
    wiring.escalate(
        detail,
        "let lemonfiber write its secret store, then run lemonfiber seed to drop the code"
            .to_owned(),
    );
    wiring
}

#[cfg(test)]
mod tests;
