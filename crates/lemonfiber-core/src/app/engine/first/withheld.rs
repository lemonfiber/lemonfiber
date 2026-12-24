//! Every value the secret store holds, withheld from the words a service may have written
//! into what a claim, a seed or a reset came to; every such word withheld whole where the
//! store cannot be read.
//!
//! A value under four characters is not withheld, and a value is found only as it is
//! stored: one an adapter writes encoded, as base64, URL-encoded or JSON-escaped, is left.

use crate::app::Ctx;
use crate::seed::{Severity, State, Wiring};

/// `wirings`, each with every value the secret store holds withheld from its words, as
/// [`wiring`] withholds them.
pub(crate) fn wirings(ctx: &Ctx, wirings: Vec<Wiring>) -> Vec<Wiring> {
    let held = held(ctx);
    wirings
        .into_iter()
        .map(|one| wiring(held.as_deref(), one))
        .collect()
}

/// What each withheld value is written as.
const WITHHELD: &str = "<withheld>";

/// Every value the secret store holds that is long enough to stand for nothing else, the
/// longest first, so none is left in part where a shorter one is found inside it; nothing
/// where the store cannot be read.
pub(crate) fn held(ctx: &Ctx) -> Option<Vec<String>> {
    crate::settings::Stores::read(ctx)
        .ok()
        .map(|stores| longest_first(stores.secrets.values().map(str::to_owned).collect()))
}

/// `values` of four characters or more, the longest first.
fn longest_first(mut values: Vec<String>) -> Vec<String> {
    values.retain(|value| value.chars().count() >= 4);
    values.sort_by(|one, other| other.len().cmp(&one.len()).then_with(|| one.cmp(other)));
    values.dedup();
    values
}

/// `text` with each of `held` withheld, the longest first; withheld whole where nothing
/// says what is held.
pub(crate) fn text(held: Option<&[String]>, text: &str) -> String {
    held.map_or_else(
        || WITHHELD.to_owned(),
        |held| {
            held.iter().fold(text.to_owned(), |text, value| {
                text.replace(value.as_str(), WITHHELD)
            })
        },
    )
}

/// `wiring` with each of `held` withheld from every word in it: what it connects, how it
/// turned out, and what it breaks and what to do about it; where nothing says what is held,
/// every word but what it connects, which lemonfiber wrote, withheld whole.
pub(crate) fn wiring(held: Option<&[String]>, wiring: Wiring) -> Wiring {
    let said = |words: &str| text(held, words);
    Wiring {
        connection: held.map_or(wiring.connection.clone(), |_| said(&wiring.connection)),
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
