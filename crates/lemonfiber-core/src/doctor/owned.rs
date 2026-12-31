//! Whether every part that belongs to whoever claims it first is held by lemonfiber.
//!
//! The read-only half of the seeding step that claims them. Seeding claims each part
//! nobody holds; this asks each who holds it, changing nothing, so an operator running a
//! diagnosis is told of a part anybody can take, one somebody else holds, and one that
//! will not say, which is never taken as held. A part not answering yet, while it starts
//! or starts again to take a claim, could not be asked, which is not the same as anybody
//! holding it.
//!
//! A part lemonfiber holds through an outside account is also asked to opt that account out
//! of each optional collection of the household's data the outside service keeps, on every
//! run, and each opt-out it does not read back as held is reported until a run reads it so.

use std::sync::Arc;

use async_trait::async_trait;

use super::{Category, Check, Finding, Verdict};
use crate::error::codes::config::{ACCOUNT_SHARING, PART_UNCLAIMED};
use crate::error::{Problem, Remedy};
use crate::plugin::Accounts;
use crate::ports::service::{Failure, Owner, Ownership, Unheld};

/// The name this check and anything answering it share.
const CHECK: &str = "config.claimed";

/// The family each part's finding is named under.
const FAMILY: &str = "config.claimed.";

/// The heading an operator reads this under.
const TITLE: &str = "Who holds each service claimed first";

/// The family each part's opt-outs are named under.
const SHARING: &str = "config.claimed.sharing.";

/// One part that belongs to whoever claims it first, as the check names it.
pub struct Part {
    /// Its id.
    pub id: String,
    /// What it is called.
    pub name: String,
    /// The settings of the secrets lemonfiber holds for it.
    pub secrets: Vec<String>,
    /// Where the accounts that decide who holds it are kept, where its plugin names other
    /// services that keep them.
    pub accounts: Option<Accounts>,
    /// Whether it is asked to opt its account out, speaking `owner.claim` at a minor that
    /// declares `opt_out`.
    pub opts: bool,
    /// Whether a host outside the stack holds the account it is claimed through.
    pub outside: bool,
}

/// Reports who holds every part that belongs to whoever claims it first.
pub struct OwnedCheck {
    /// Every such part on this machine, each asked over its contract, or nothing where
    /// it cannot be asked.
    parts: Vec<(Part, Option<Arc<dyn Ownership>>)>,
}

impl OwnedCheck {
    /// A check over `parts`.
    #[must_use]
    pub fn new(parts: Vec<(Part, Option<Arc<dyn Ownership>>)>) -> Self {
        Self { parts }
    }
}

#[async_trait]
impl Check for OwnedCheck {
    fn category(&self) -> Category {
        Category::Config
    }

    async fn run(&self) -> Vec<Finding> {
        ran(self).await
    }
}

/// Who holds every part, where there is one to ask.
async fn ran(check: &OwnedCheck) -> Vec<Finding> {
    if check.parts.is_empty() {
        return vec![Finding::in_category(
            Category::Config,
            CHECK,
            TITLE,
            Verdict::Skipped {
                reason: "no service here belongs to whoever claims it first".to_owned(),
            },
        )];
    }
    let mut findings = Vec::with_capacity(check.parts.len());
    for (part, owner) in &check.parts {
        let held = match owner.as_deref() {
            Some(owner) => Some(owner.owner().await),
            None => None,
        };
        let ours = matches!(held, Some(Ok(Owner::Ours)));
        let opts = part.opts && ours;
        findings.push(
            Finding::in_category(
                Category::Config,
                &format!("{FAMILY}{}", part.id),
                &format!("Who holds {}", part.name),
                asked(part, held),
            )
            .about(&part.id),
        );
        if let Some(owner) = owner.as_deref().filter(|_| opts) {
            findings.extend(sharing(part, owner.opt_out().await));
        }
        if ours && !part.opts && part.outside {
            findings.push(unasked(part));
        }
    }
    findings
}

/// What `part`, held by lemonfiber, answered being asked to opt its account out: a finding
/// for each opt-out it does not hold, none where it holds every one, and one saying so where
/// it keeps none or could not be asked.
fn sharing(part: &Part, answered: Result<Vec<Unheld>, Failure>) -> Vec<Finding> {
    let name = part.name.as_str();
    let finding = |id: &str, verdict| {
        Finding::in_category(
            Category::Config,
            &format!("{SHARING}{}{id}", part.id),
            &format!("What {name}'s account shares"),
            verdict,
        )
        .about(&part.id)
    };
    match answered {
        Ok(unheld) => unheld
            .iter()
            .map(|one| {
                finding(
                    &format!(".{}", one.opt_out),
                    Verdict::Warn(shared(name, one)),
                )
            })
            .collect(),
        Err(Failure::Unsupported { .. }) => vec![finding(
            "",
            Verdict::Skipped {
                reason: format!("{name} is held with no outside account, so it keeps no opt-out"),
            },
        )],
        Err(failure) => vec![finding(
            "",
            Verdict::Unverified {
                reason: format!("{name} could not be asked to opt its account out: {failure}"),
                remedy: starting(),
            },
        )],
    }
}

/// That `part`, held by lemonfiber through an outside account, was not asked to opt that
/// account out, since its plugin cannot be asked.
fn unasked(part: &Part) -> Finding {
    let name = part.name.as_str();
    Finding::in_category(
        Category::Config,
        &format!("{SHARING}{}", part.id),
        &format!("What {name}'s account shares"),
        Verdict::Unverified {
            reason: format!(
                "{name}'s plugin is from before it could be asked to opt its account out, so \
                 what that account shares is not known"
            ),
            remedy: Remedy::new(format!(
                "Update {name}'s plugin and run the diagnosis again, or read the privacy \
                 settings of the account {name} is claimed through"
            )),
        },
    )
    .about(&part.id)
}

/// The opt-out `unheld` that `name`'s account does not hold, as the problem reported, with
/// what the outside service answered as its detail.
pub(crate) fn shared(name: &str, unheld: &Unheld) -> Problem {
    let status = unheld.status.map_or_else(
        || "no status".to_owned(),
        |status| format!("status {status}"),
    );
    Problem::new(
        ACCOUNT_SHARING,
        format!(
            "{name}'s account still shares what {} opts out of",
            unheld.opt_out
        ),
        format!(
            "lemonfiber asked the outside service {name} is claimed through to turn on {} for \
             the account, and did not read it back as on, so the account still shares that \
             data. {name} is claimed and works.",
            unheld.opt_out
        ),
        Remedy::new(format!(
            "Run the diagnosis again later, or turn on {} in the privacy settings of the \
             account {name} is claimed through",
            unheld.opt_out
        )),
    )
    .with_detail(format!("it answered with {status}: {}", unheld.answer))
}

/// Who holds `part`, as a verdict, where it answered `held`, or nothing where it cannot be
/// asked over its contract.
fn asked(part: &Part, held: Option<Result<Owner, Failure>>) -> Verdict {
    let name = part.name.as_str();
    let Some(held) = held else {
        return Verdict::Warn(unknown(name, "it cannot be asked over its contract"));
    };
    match held {
        Ok(Owner::Ours) => Verdict::Pass {
            note: Some(format!(
                "{name} is held with the credential lemonfiber minted for it"
            )),
        },
        Ok(Owner::Settling) => Verdict::Pass {
            note: Some(format!("{name} is taking up lemonfiber's claim")),
        },
        Ok(Owner::Open) => Verdict::Warn(Problem::new(
            PART_UNCLAIMED,
            format!("Nobody holds {name}"),
            crate::seed::run::owning::opened(name),
            Remedy::new(format!(
                "Run lemonfiber seed to claim {name}, or lemonfiber reset where lemonfiber \
                 claimed it before"
            )),
        )),
        Ok(Owner::Theirs) => Verdict::Warn(Problem::new(
            PART_UNCLAIMED,
            format!("Somebody else holds {name}"),
            crate::seed::run::owning::refusal(name, &part.secrets, part.accounts.as_ref()),
            freeing(name, part.accounts.as_ref()),
        )),
        Err(failure) => Verdict::Unverified {
            reason: format!("{name} could not be asked who holds it: {failure}"),
            remedy: starting(),
        },
    }
}

/// What frees `name` from whoever else holds it: deleting where its `accounts` are kept, or
/// resetting its configuration where its plugin names nowhere.
fn freeing(name: &str, accounts: Option<&Accounts>) -> Remedy {
    accounts.map_or_else(
        || {
            Remedy::new(format!(
                "If that was not you, reset {name}'s configuration and run lemonfiber seed"
            ))
        },
        |accounts| {
            Remedy::new(format!(
                "Remove {}, delete what is named below, and install it again: only a {name} \
                 holding no account can be claimed",
                accounts.plugin
            ))
            .with_detail(accounts.listed())
        },
    )
}

/// A part that cannot be asked who holds it at all, which may be anybody.
fn unknown(name: &str, why: &str) -> Problem {
    Problem::new(
        PART_UNCLAIMED,
        format!("Anybody may hold {name}"),
        format!("{name} could not be asked who holds it: {why}"),
        starting(),
    )
}

/// What gets an answer from a part that is not answering yet.
fn starting() -> Remedy {
    Remedy::new("Check the service is up and has finished starting, then run the diagnosis again")
        .with_detail("lemonfiber status")
}

#[cfg(test)]
mod tests;
