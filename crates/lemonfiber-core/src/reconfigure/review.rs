//! What a proposed change would do, worked out before anything is written.
//!
//! The catalogue beside this says what revising an answer costs. This says what one
//! particular revision *is*: the setting it names, what that setting holds now, what it
//! would hold, and whether the proposal has cleared everything standing between it and
//! the file.
//!
//! A proposal is a thing in its own right rather than a step inside a write, because
//! three of the four ways it can end write nothing at all. A change nobody has said yes
//! to is staged; a replacement credential the service refused is turned away; a setting
//! that already holds what was asked for has nothing to do. Only the fourth reaches the
//! file, and the report says which of the four happened rather than leaving the operator
//! to infer it from a value they would have to read back.
//!
//! Values are withheld here on the way in, by the rule the settings listing already
//! withholds by, so a diff of a password is a diff of two redactions. The comparison
//! that decides whether anything differs is made on what was given, before the
//! withholding — two different secrets are two different values, and a diff that read
//! them after redaction would call every password change a no-op.

use serde::Serialize;

use super::{consequential, cost, Cost, Findings};
use crate::config::store::showing;
use crate::validate::Validation;

/// Where a proposed change stands once it has been read against what is in force.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Stance {
    /// The setting already holds what was asked for. Nothing to apply, nothing to
    /// confirm, and the file is not touched — a write of the same value would move
    /// the file's own timestamp and read afterwards as an edit somebody made.
    Unchanged,
    /// Staged and not applied: nothing has been written. Either nobody has said a yes
    /// that covers it yet, or it was rehearsed.
    ///
    /// The default, because nothing having happened yet is what every act starts as,
    /// and a report built and not filled in should say that rather than claim it acted.
    #[default]
    Pending,
    /// Turned away. It cannot be applied safely, the file is exactly as it was, and
    /// the refusal says why.
    Blocked,
    /// Written.
    Applied,
}

/// The difference between the configuration in force and the one proposed.
///
/// One setting, because one call changes one setting. What makes it a diff rather than
/// a value is `from`: an operator deciding whether to go ahead is deciding between two
/// things, and a report that showed only the new one would be asking them to remember
/// the old one correctly.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "ConfigChange")]
pub struct Change {
    /// The setting the change names.
    pub key: String,
    /// What it holds now, withheld where it is a credential, and absent where the
    /// setting holds nothing yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// What it would hold, withheld the same way.
    pub to: String,
    /// Whether applying it is cheap or consequential.
    pub cost: Cost,
}

/// A proposed change, read against what is in force, and where it stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Review {
    /// The difference, as it would be applied.
    pub change: Change,
    /// Where the proposal stands.
    pub stance: Stance,
    /// Why nothing was written, where nothing was and the reason is not simply that
    /// somebody has yet to say yes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refusal: Option<crate::error::Reason>,
    /// What proving the replacement credential came to, where one was proven.
    ///
    /// A replacement is proven against its live service before the credential it
    /// replaces is discarded, so this is present for exactly those settings and
    /// absent everywhere else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proof: Option<Validation>,
    /// What the change comes to on this machine, beyond the value it changes.
    ///
    /// Filled by whoever went and asked — the services where they file, the clients
    /// what they are fetching — and empty on every change that comes to nothing
    /// beyond its value. Carried on a staged proposal as well as an applied one: a
    /// review that withheld this until after the yes would be asking for a yes to
    /// something unstated.
    #[serde(default)]
    pub findings: Findings,
    /// What agrees to this change as it is reviewed here: sent back, it is the yes to the
    /// change, to each service it stops or restarts and to each download it interrupts, and
    /// to nothing the review does not tell. Only while the change is pending.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offer: Option<String>,
}

impl Review {
    /// The proposal as it stands before anything has been asked of a service.
    ///
    /// `held` is what the setting holds now and `wanted` what it would hold, both as
    /// they were given rather than as they will be shown; `consent` is what the
    /// operator has said about it.
    #[must_use]
    pub fn proposed(key: &str, held: Option<&str>, wanted: &str, consent: &Consent) -> Self {
        let stance = if held == Some(wanted) {
            Stance::Unchanged
        } else if consent.rehearsing || !consent.yes.covers(key) {
            Stance::Pending
        } else {
            Stance::Applied
        };
        Self {
            change: Change {
                key: key.to_owned(),
                from: held.map(|value| shown(key, value)),
                to: shown(key, wanted),
                cost: cost(key),
            },
            stance,
            refusal: None,
            proof: None,
            findings: Findings::default(),
            offer: None,
        }
    }

    /// Whether this proposal reaches the file.
    #[must_use]
    pub const fn writes(&self) -> bool {
        matches!(self.stance, Stance::Applied)
    }

    /// Whether this proposal changes, or would change, what is in force.
    ///
    /// True of a staged change as well as an applied one: staged means it has not
    /// happened yet, not that it would do nothing. False of a refusal, which is a
    /// change that is not going to happen at all.
    #[must_use]
    pub const fn differs(&self) -> bool {
        matches!(self.stance, Stance::Pending | Stance::Applied)
    }

    /// The same proposal, carrying what proving the replacement credential came to.
    #[must_use]
    pub fn proven(mut self, proof: Validation) -> Self {
        self.proof = Some(proof);
        self
    }

    /// The same proposal, turned away with the file left as it was.
    ///
    /// The sentence carries the way past it where there is one — work still in flight is
    /// the operator's own call, and it says how to make it. A refusal nobody may
    /// override, a replacement its service refused or nothing could reach among them,
    /// says what to do instead, because a refusal with no way past it is what people go
    /// and edit the file to get around.
    #[must_use]
    pub fn blocked(mut self, refusal: impl Into<crate::error::Reason>) -> Self {
        self.stance = Stance::Blocked;
        self.refusal = Some(refusal.into());
        self
    }

    /// The same proposal, carrying what was found about it on this machine.
    #[must_use]
    pub fn finding(mut self, findings: Findings) -> Self {
        self.findings = findings;
        self
    }
}

/// How far whoever asked for a change has said yes to it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Yes {
    /// Nothing was said, which asks for the review and writes nothing.
    #[default]
    Unsaid,
    /// The change was typed as a command, which is the yes to one that is not consequential.
    Typed,
    /// What the change costs was agreed to.
    Agreed,
    /// The offer a review carried was sent back, which is the yes to that review alone.
    Offer(String),
}

impl Yes {
    /// Whether this is all the yes a change to `key` needs to be written, before anything
    /// is read: never an offer, which is held against the review it was read in.
    #[must_use]
    pub fn covers(&self, key: &str) -> bool {
        match self {
            Self::Unsaid | Self::Offer(_) => false,
            Self::Typed => !consequential(key),
            Self::Agreed => true,
        }
    }
}

/// What the operator has said about this particular change.
///
/// Two answers rather than one flag, because they are different things: whether this
/// run writes at all, and whether a change with a consequence has been agreed to. A
/// rehearsal of a consequential change is staged for the first reason and would be
/// staged for the second, and collapsing them would make a rehearsal that carried a
/// yes look like a change that had been applied.
pub struct Consent {
    /// How far the operator has said yes to this change.
    pub yes: Yes,
    /// Whether this run only reports what it would do.
    pub rehearsing: bool,
}

/// A value as a report may show it.
///
/// The settings listing's own rule rather than a second one beside it: a difference
/// that redacted by a rule of its own would be a second list to keep in step with the
/// first, and the two would disagree on exactly the settings nobody thought about.
fn shown(key: &str, value: &str) -> String {
    showing(key, value).value
}

#[cfg(test)]
mod tests;
