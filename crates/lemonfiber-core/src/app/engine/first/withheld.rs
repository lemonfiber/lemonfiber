//! Every value the secret store holds, withheld from the words a service may have written
//! into what a claim, a seed or a reset came to; every such word withheld whole where the
//! store cannot be read.
//!
//! A value under four characters is not withheld, and a value is found only as it is
//! stored: one an adapter writes encoded, as base64, URL-encoded or JSON-escaped, is left.
//! The name lemonfiber gives an account it sets up is no secret and is not withheld where it
//! is held as the username an adapter signs in with; the same value held as anything else is.

use std::collections::BTreeSet;

use lemonfiber_contract::adapter::UPSTREAM_USERNAME;

use crate::app::Ctx;
use crate::model::{FirstStart, Unchecked, Unclaimed, Unstopped};
use crate::plugin::{Proving, Verdict};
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

/// Every value the secret store holds that is a secret and long enough to stand for nothing
/// else, the longest first, so none is left in part where a shorter one is found inside it;
/// nothing where the store cannot be read.
pub(crate) fn held(ctx: &Ctx) -> Option<Vec<String>> {
    crate::settings::Stores::read(ctx).ok().map(|stores| {
        let usernames = usernames(ctx);
        let secret = |name: &str, value: &str| {
            !(usernames.contains(name) && crate::credential::names_an_account(value))
        };
        longest_first(
            stores
                .secrets
                .values()
                .filter(|(name, value)| secret(name, value))
                .map(|(_, value)| value.to_owned())
                .collect(),
        )
    })
}

/// The name each username an installed adapter signs in to its upstream with is held under;
/// none where what is installed cannot be read.
fn usernames(ctx: &Ctx) -> BTreeSet<String> {
    crate::app::plugins::read_or_empty(ctx)
        .installed()
        .iter()
        .flat_map(|plugin| {
            plugin.services.iter().filter_map(|placed| {
                placed
                    .upstream_held(&plugin.plugin)
                    .remove(UPSTREAM_USERNAME)
            })
        })
        .collect()
}

/// `values` of four characters or more, the longest first.
pub(crate) fn longest_first(mut values: Vec<String>) -> Vec<String> {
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
    let connection = held.map_or(wiring.connection.clone(), |_| said(&wiring.connection));
    Wiring {
        connection,
        ..reworded(&said, wiring)
    }
}

/// `wiring` with every word in it but what it connects as `said` says it.
fn reworded(said: &dyn Fn(&str) -> String, wiring: Wiring) -> Wiring {
    Wiring {
        connection: wiring.connection,
        state: state(said, wiring.state),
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

/// `first` with each of `held` withheld from every word an adapter, an upstream or the
/// engine may have written into it: each claim, why each part was not claimed, not
/// checked or not stopped, what each proof came to, and why the proofs were not asked.
pub(crate) fn first_start(held: Option<&[String]>, first: FirstStart) -> FirstStart {
    started(&|one| wiring(held, one), &|words| text(held, words), first)
}

/// `first` as a key is handed it: without the lines of a service any word of it quotes.
pub(crate) fn unquoted(first: FirstStart) -> FirstStart {
    let said = |words: &str| crate::error::unquoted(words).to_owned();
    started(&|one| reworded(&said, one), &said, first)
}

/// `first` with each claim as `claim` gives it, and every other word an adapter, an upstream
/// or the engine may have written into it as `said` says it.
fn started(
    claim: &dyn Fn(Wiring) -> Wiring,
    said: &dyn Fn(&str) -> String,
    first: FirstStart,
) -> FirstStart {
    FirstStart {
        claimed: first.claimed.into_iter().map(claim).collect(),
        unclaimed: first
            .unclaimed
            .into_iter()
            .map(|one| Unclaimed {
                why: said(&one.why),
                ..one
            })
            .collect(),
        unchecked: first
            .unchecked
            .into_iter()
            .map(|one| Unchecked {
                why: said(&one.why),
                ..one
            })
            .collect(),
        proved: first
            .proved
            .into_iter()
            .map(|one| proving(said, one))
            .collect(),
        stopped: first.stopped,
        unstopped: first
            .unstopped
            .into_iter()
            .map(|one| Unstopped {
                because: said(&one.because),
                ..one
            })
            .collect(),
        unasked: first.unasked.map(|why| said(&why)),
    }
}

/// `proving` with what asking it came to as `said` says it.
fn proving(said: &dyn Fn(&str) -> String, proving: Proving) -> Proving {
    let came_to = proving.came_to.map(|verdict| match verdict {
        Verdict::Failed { faults } => Verdict::Failed {
            faults: faults.iter().map(|fault| said(fault)).collect(),
        },
        Verdict::Unproven { why } => Verdict::Unproven { why: said(&why) },
        Verdict::Open { why } => Verdict::Open { why: said(&why) },
        Verdict::FailingAsDeclared { declared } => Verdict::FailingAsDeclared {
            declared: declared
                .into_iter()
                .map(|one| crate::plugin::FailingAsDeclared {
                    held: said(&one.held),
                    place: one.place.map(|place| said(&place)),
                    ..one
                })
                .collect(),
        },
        Verdict::Passed => Verdict::Passed,
    });
    Proving { came_to, ..proving }
}

/// `state` with every word in it but the id of a service it names, which lemonfiber wrote,
/// as `said` says it.
fn state(said: &dyn Fn(&str) -> String, state: State) -> State {
    let maybe = |words: Option<String>| words.map(|words| said(&words));
    match state {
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
        State::LeftOff { reason } => State::LeftOff {
            reason: said(&reason),
        },
        State::Observed { reason } => State::Observed {
            reason: said(&reason),
        },
        State::Kept { path } => State::Kept { path: said(&path) },
        State::Conflicted { yours, ours } => State::Conflicted {
            yours: maybe(yours),
            ours: said(&ours),
        },
        State::WouldWire { yours, ours } => State::WouldWire {
            yours: maybe(yours),
            ours: maybe(ours),
        },
        State::NotGranted { credential, cure } => State::NotGranted {
            credential: said(&credential),
            cure: said(&cure),
        },
        State::Restarted { service, left } => State::Restarted {
            service,
            left: maybe(left),
        },
        unworded @ (State::Wired
        | State::AlreadyWired
        | State::Drifted
        | State::Stale
        | State::Adopted
        | State::Unmanaged
        | State::WouldAdopt
        | State::TakenBack
        | State::WouldTakeBack) => unworded,
    }
}

#[cfg(test)]
mod tests;
