//! Which accounts nobody can sign in to since the media server locked them after wrong
//! passwords, and opening one that was left closed past its time.
//!
//! **Only a lock whose record says what it set aside is opened.** An account somebody switched
//! off, and one nobody can say that of, is named and left as it is.

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use async_trait::async_trait;

use super::{Category, Check, Finding, Mend, Reported, Verdict};
use crate::household::locked::{asked, closed, Against, Asked, Stands};
use crate::instant::Instant;
use crate::origin::Origin;
use crate::ports::service::{Declining, Household, LockedOut, LockedOuts, Member};
use crate::repair::{Attempt, Repair};

mod opening;
pub(crate) mod starting;
mod wording;

/// The name this check reports against, and what each account's finding begins with.
const CHECK: &str = "services.locked-out";

/// The heading an operator reads this under.
const TITLE: &str = "Accounts locked after wrong passwords";

/// The decline service of the stack as it can be reached, and started again.
#[async_trait]
pub(crate) trait Service: Send + Sync {
    /// The service as the core asks it, nothing where it does not answer.
    async fn reached(&self) -> Option<Arc<dyn Declining>>;

    /// Start it again.
    ///
    /// # Errors
    ///
    /// Why it did not start.
    async fn started_again(&self) -> Result<(), String>;
}

/// What the check asks.
pub(crate) struct Locked {
    /// The decline service's id in the stack.
    pub(crate) id: String,
    /// The decline service.
    pub(crate) service: Arc<dyn Service>,
    /// Whether the engine holds a container of it, running or not.
    pub(crate) made: bool,
    /// The media server's id in the stack, where the stack runs one.
    pub(crate) server: Option<String>,
    /// The media server's accounts, where they can be asked for.
    pub(crate) household: Option<Arc<dyn Household>>,
    /// When each account was last given a new way in, by its id.
    pub(crate) resets: BTreeMap<String, Instant>,
    /// The moment this run judges locks at.
    pub(crate) now: Instant,
}

/// What was found that can be put right.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Wrong {
    /// The decline service does not answer.
    Silent,
    /// The account this lock is on was left closed, and what was set aside of it is recorded.
    LeftClosed(LockedOut),
}

/// Names every account that is locked, and opens the ones left closed.
pub(crate) struct LockedOutCheck {
    /// What it asks, nothing where the stack runs no decline service.
    asked: Option<Locked>,
    /// What the run found that can be put right.
    wrong: OnceLock<Vec<Wrong>>,
}

impl LockedOutCheck {
    /// A check asking `asked`.
    #[must_use]
    pub(crate) const fn new(asked: Option<Locked>) -> Self {
        Self {
            asked,
            wrong: OnceLock::new(),
        }
    }

    /// Everything the run found that can be put right.
    fn found(&self) -> impl Iterator<Item = &Wrong> {
        self.wrong.get().into_iter().flatten()
    }
}

#[async_trait]
impl Check for LockedOutCheck {
    fn category(&self) -> Category {
        Category::Services
    }

    fn reports(&self) -> Option<Reported> {
        Some(Reported {
            check: CHECK.to_owned(),
            service: self.asked.as_ref().map(|locked| locked.id.clone()),
            origin: Origin::Bundled,
        })
    }

    async fn run(&self) -> Vec<Finding> {
        ran(self).await
    }

    fn mender(&self) -> Option<&dyn Mend> {
        Some(self)
    }
}

#[async_trait]
impl Mend for LockedOutCheck {
    fn repairs(&self, found: &[Finding]) -> Vec<Repair> {
        self.found()
            .map(wording::offered)
            .filter(|repair| {
                found.iter().any(|finding| {
                    finding.check == repair.check
                        && matches!(finding.verdict, Verdict::Warn(_) | Verdict::Fail(_))
                })
            })
            .collect()
    }

    fn writes_to(&self, repair: &Repair) -> Vec<String> {
        let written = |locked: &Locked| match repair.check.as_str() {
            CHECK => Some(locked.id.clone()),
            _ => locked.server.clone(),
        };
        self.asked.as_ref().and_then(written).into_iter().collect()
    }

    async fn mend(&self, repair: &Repair) -> Attempt {
        opening::mended(self, repair).await
    }
}

/// The name the finding on the account `lock` is on carries.
fn reported_as(lock: &LockedOut) -> String {
    format!("services.locked-out.{}", lock.account)
}

/// What the decline service says of locks, as findings.
async fn ran(check: &LockedOutCheck) -> Vec<Finding> {
    let Some(locked) = &check.asked else {
        return vec![Finding::in_category(
            Category::Services,
            CHECK,
            TITLE,
            wording::skipped("this stack has no service that lets a locked account in again"),
        )];
    };
    let (findings, wrong) = match recorded(locked).await {
        Asked::Read(locks) => {
            let accounts = match &locked.household {
                Some(household) => household.household().await.ok(),
                None => None,
            };
            judged(locked, &locks, accounts.as_deref())
        }
        Asked::NotNeeded => (
            vec![(
                CHECK.to_owned(),
                wording::skipped("this media server lets an account it locked in again by itself"),
            )],
            Vec::new(),
        ),
        Asked::Unanswered if !locked.made => (
            vec![(
                CHECK.to_owned(),
                wording::skipped(
                    "the engine names no container of the service that lets a locked account in \
                     again, so it cannot be asked which are locked",
                ),
            )],
            Vec::new(),
        ),
        Asked::Unanswered => (
            vec![(CHECK.to_owned(), Verdict::Warn(wording::silent()))],
            vec![Wrong::Silent],
        ),
    };
    for (about, verdict) in &findings {
        crate::plugin::reaching::looked(&format!("finding {about}: {verdict:?}"));
    }
    let _ = check.wrong.set(wrong);
    findings
        .into_iter()
        .map(|(check, verdict)| {
            Finding::in_category(Category::Services, &check, TITLE, verdict).about(&locked.id)
        })
        .collect()
}

/// What the decline service recorded, asked afresh.
async fn recorded(locked: &Locked) -> Asked {
    match locked.service.reached().await {
        Some(service) => asked(service.as_ref()).await,
        None => Asked::Unanswered,
    }
}

/// What `locks` come to against `accounts`, each by the name it is reported under, and what
/// of it can be put right.
fn judged(
    locked: &Locked,
    locks: &LockedOuts,
    accounts: Option<&[Member]>,
) -> (Vec<(String, Verdict)>, Vec<Wrong>) {
    let against = Against {
        accounts,
        resets: &locked.resets,
        now: locked.now,
    };
    let closed = closed(&locks.locks, &against);
    let mut found: Vec<(String, Verdict)> = closed
        .iter()
        .map(|one| (reported_as(one.lock), wording::verdict(one)))
        .collect();
    let often = wording::guessed_at(&locks.locks);
    found.extend(often.into_iter().map(|(lock, times)| {
        let check = format!("{}.often", reported_as(lock));
        (check, Verdict::Warn(wording::guessed(lock, times)))
    }));
    found.extend(wording::blind(locks).map(|problem| (CHECK.to_owned(), Verdict::Warn(problem))));
    if found.is_empty() {
        let note = Some("nobody is locked out".to_owned());
        found.push((CHECK.to_owned(), Verdict::Pass { note }));
    }
    let wrong = closed
        .iter()
        .filter(|one| one.stands == Stands::LeftClosed && one.lock.aside.is_some())
        .map(|one| Wrong::LeftClosed(one.lock.clone()))
        .collect();
    (found, wrong)
}

#[cfg(test)]
mod tests;
