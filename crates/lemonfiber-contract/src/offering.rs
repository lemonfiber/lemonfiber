//! Which operations of a contract an adapter offers, as the adapter states it once and as
//! its manifest and the adapter itself carry it.
//!
//! An adapter offers an operation unless it refuses it whatever is asked and whatever its
//! upstream's release, licence or settings. It names the ones it refuses so, each with why;
//! what it offers follows from that and the minor it declares, and is written nowhere else.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

/// One operation of one contract, by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Named {
    /// The capability whose contract holds it.
    pub capability: &'static str,
    /// The contract's major.
    pub major: u32,
    /// The operation.
    pub operation: &'static str,
    /// The minor of its major it was added at.
    pub since: u32,
}

/// An operation an adapter says something of, and why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reasoned {
    /// The operation.
    pub operation: Named,
    /// Why, for a person.
    pub why: &'static str,
}

/// One contract as an adapter speaks it: the minor it declares, and what it says of its
/// operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spoken {
    /// The capability.
    pub capability: &'static str,
    /// The contract's major.
    pub major: u32,
    /// The minor it knows every operation and field up to.
    pub minor: u32,
    /// Every operation of the contract.
    pub operations: &'static [Named],
    /// Each operation it refuses whatever is asked.
    pub withheld: &'static [Reasoned],
    /// Each operation it offers that every recording of answers as refused.
    pub unshown: &'static [Reasoned],
    /// Each operation above the minor it declares that it answers already.
    pub ahead: &'static [Named],
}

/// What a service offers of one contract.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "OfferedOperations")]
pub struct Offered {
    /// Each operation it offers.
    pub operations: BTreeSet<String>,
    /// Each of them that every recording of answers as refused, to why.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub unshown: BTreeMap<String, String>,
}

/// What a service offers of each contract it speaks, by `capability@major`; nothing where it
/// states nothing.
pub type Offers = BTreeMap<String, Offered>;

impl Spoken {
    /// The same contract, refusing each operation `withheld` names whatever is asked.
    #[must_use]
    pub const fn without(mut self, withheld: &'static [Reasoned]) -> Self {
        self.withheld = withheld;
        self
    }

    /// The same contract, no recording showing any operation `unshown` names answered.
    #[must_use]
    pub const fn unshown(mut self, unshown: &'static [Reasoned]) -> Self {
        self.unshown = unshown;
        self
    }

    /// The same contract, answering each operation `ahead` names before the minor it declares
    /// holds it: for a service recorded from the image published before the minor is raised.
    #[must_use]
    pub const fn answering_ahead(mut self, ahead: &'static [Named]) -> Self {
        self.ahead = ahead;
        self
    }

    /// The contract, as `capability@major`.
    #[must_use]
    pub fn contract(&self) -> String {
        crate::spoken(self.capability, self.major)
    }

    /// The contract as a manifest names it: `capability@major`, or `capability@major.minor`
    /// where it declares one above `0`.
    #[must_use]
    pub fn declared(&self) -> String {
        if self.minor == 0 {
            self.contract()
        } else {
            crate::spoken_at(self.capability, self.major, self.minor)
        }
    }

    /// Why it refuses `operation` whatever is asked, where it does.
    #[must_use]
    pub fn withholds(&self, operation: &str) -> Option<&'static str> {
        reason(self.withheld, operation)
    }

    /// Whether `operation` came to the contract at a minor above the one it declares, and it
    /// does not say that it answers it already.
    #[must_use]
    pub fn predates(&self, operation: &str) -> bool {
        self.operations.iter().any(|one| {
            one.operation == operation && one.since > self.minor && !self.ahead.contains(one)
        })
    }

    /// Whether it offers `operation`: one at or below the minor it declares that it does not
    /// withhold.
    #[must_use]
    pub fn offers(&self, operation: &Named) -> bool {
        operation.since <= self.minor && self.withholds(operation.operation).is_none()
    }

    /// What it offers.
    #[must_use]
    pub fn offered(&self) -> Offered {
        Offered {
            operations: self
                .operations
                .iter()
                .filter(|operation| self.offers(operation))
                .map(|operation| operation.operation.to_owned())
                .collect(),
            unshown: self
                .unshown
                .iter()
                .map(|one| (one.operation.operation.to_owned(), one.why.to_owned()))
                .collect(),
        }
    }
}

/// Why `reasoned` names `operation`, where it does.
fn reason(reasoned: &[Reasoned], operation: &str) -> Option<&'static str> {
    reasoned
        .iter()
        .find(|one| one.operation.operation == operation)
        .map(|one| one.why)
}

#[cfg(test)]
mod tests;
