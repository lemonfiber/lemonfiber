//! Every value the secret store holds, withheld from the words an adapter may have written
//! into what a claim came to.

use crate::app::Ctx;
use crate::seed::{Severity, State, Wiring};

/// What each withheld value is written as.
const WITHHELD: &str = "<withheld>";

/// Every value the secret store holds that is long enough to stand for nothing else, the
/// longest first, so none is left in part where a shorter one is found inside it.
pub(super) fn held(ctx: &Ctx) -> Vec<String> {
    longest_first(
        crate::settings::Stores::of(ctx)
            .secrets
            .values()
            .map(str::to_owned)
            .collect(),
    )
}

/// `values` of four characters or more, the longest first.
fn longest_first(mut values: Vec<String>) -> Vec<String> {
    values.retain(|value| value.chars().count() >= 4);
    values.sort_by(|one, other| other.len().cmp(&one.len()).then_with(|| one.cmp(other)));
    values.dedup();
    values
}

/// `text` with each of `held` withheld, the longest first.
pub(super) fn text(held: &[String], text: &str) -> String {
    held.iter().fold(text.to_owned(), |text, value| {
        text.replace(value.as_str(), WITHHELD)
    })
}

/// `wiring` with each of `held` withheld from every word in it: what it connects, how it
/// turned out, and what it breaks and what to do about it.
pub(super) fn wiring(held: &[String], wiring: Wiring) -> Wiring {
    let said = |words: &str| text(held, words);
    Wiring {
        connection: said(&wiring.connection),
        state: match wiring.state {
            State::Failed { detail } => State::Failed {
                detail: said(&detail),
            },
            State::Refused { reason } => State::Refused {
                reason: said(&reason),
            },
            State::Skipped { reason } => State::Skipped {
                reason: said(&reason),
            },
            State::Unmatched { reason } => State::Unmatched {
                reason: said(&reason),
            },
            other => other,
        },
        severity: match wiring.severity {
            Severity::Warning {
                breakage,
                remediation,
            } => Severity::Warning {
                breakage: said(&breakage),
                remediation: said(&remediation),
            },
            Severity::Informational => Severity::Informational,
        },
    }
}

#[cfg(test)]
mod tests;
