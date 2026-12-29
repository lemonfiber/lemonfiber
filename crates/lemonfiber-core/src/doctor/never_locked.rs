//! Which accounts the media server never locks after wrong passwords, and having it lock them.
//!
//! lemonfiber's own account is left out: its password is drawn at random, and a number would let
//! anybody lock lemonfiber out.

use std::sync::OnceLock;

use async_trait::async_trait;

use super::{Category, Check, Finding, Mend, Reported, Verdict};
use crate::app::members::{self, is_lemonfibers_own};
use crate::app::Ctx;
use crate::error::codes::lockout::{LOCKS_NOBODY, NEVER_LOCKED};
use crate::error::{Problem, Remedy};
use crate::household::locked::Asked;
use crate::household::run::locks_here;
use crate::origin::Origin;
use crate::ports::service::{Locks, Member, ASK_FOR_REPAIRS};
use crate::repair::{Attempt, Repair};

/// The name this check reports against, and what each account's finding begins with.
const CHECK: &str = "services.never-locked";

/// The heading an operator reads this under.
const TITLE: &str = "Accounts the media server never locks";

/// How many wrong passwords an account is locked after, where lemonfiber sets the number.
const WRONG: u32 = 5;

/// What the run found that can be put right.
struct Found {
    /// Each account that is never locked, an administrator's first.
    never: Vec<Member>,
    /// Whether the stack lets a locked account in again by itself.
    let_in_again: bool,
}

/// Names every account that is never locked, and has the media server lock it.
pub(crate) struct NeverLockedCheck {
    /// The machine asked.
    ctx: Ctx,
    /// The media server's id in the stack, where the stack runs one.
    server: Option<String>,
    /// What the run found that can be put right.
    found: OnceLock<Found>,
}

impl NeverLockedCheck {
    /// A check of the household `ctx` holds at `server`.
    #[must_use]
    pub(crate) const fn new(ctx: Ctx, server: Option<String>) -> Self {
        Self {
            ctx,
            server,
            found: OnceLock::new(),
        }
    }
}

#[async_trait]
impl Check for NeverLockedCheck {
    fn category(&self) -> Category {
        Category::Services
    }

    fn reports(&self) -> Option<Reported> {
        Some(Reported {
            check: CHECK.to_owned(),
            service: self.server.clone(),
            origin: Origin::Bundled,
        })
    }

    async fn run(&self) -> Vec<Finding> {
        let verdicts = match accounts(&self.ctx).await {
            Ok(accounts) => {
                let verdicts = judged(&accounts);
                let _ = self.found.set(Found {
                    let_in_again: matches!(locks_here(&self.ctx).await, Asked::Read(_)),
                    never: never(accounts),
                });
                verdicts
            }
            Err(verdict) => vec![(CHECK.to_owned(), verdict)],
        };
        verdicts
            .into_iter()
            .map(|(check, verdict)| {
                let finding = Finding::in_category(Category::Services, &check, TITLE, verdict);
                match &self.server {
                    Some(server) => finding.about(server),
                    None => finding,
                }
            })
            .collect()
    }

    fn mender(&self) -> Option<&dyn Mend> {
        Some(self)
    }
}

#[async_trait]
impl Mend for NeverLockedCheck {
    fn repairs(&self, found: &[Finding]) -> Vec<Repair> {
        let Some(held) = self.found.get() else {
            return Vec::new();
        };
        held.never
            .iter()
            .map(|account| offered(account, held.let_in_again))
            .filter(|repair| {
                found.iter().any(|finding| {
                    finding.check == repair.check && matches!(finding.verdict, Verdict::Warn(_))
                })
            })
            .collect()
    }

    fn writes_to(&self, _: &Repair) -> Vec<String> {
        self.server.clone().into_iter().collect()
    }

    async fn mend(&self, repair: &Repair) -> Attempt {
        let account = self
            .found
            .get()
            .into_iter()
            .flat_map(|held| &held.never)
            .find(|account| reported_as(account) == repair.check);
        match account {
            Some(account) => locking(&self.ctx, account).await,
            None => stopped("nothing this check found answers to that repair, so nothing changed"),
        }
    }
}

/// The accounts somebody can guess at: every one that is switched on, but lemonfiber's own. The
/// verdict that stands for all of them where they cannot be asked for.
async fn accounts(ctx: &Ctx) -> Result<Vec<Member>, Verdict> {
    let Some(server) = members::household(ctx).await else {
        return Err(Verdict::Skipped {
            reason: "there is no media server to ask who is in the household".to_owned(),
        });
    };
    let Ok(mut accounts) = server.household().await else {
        return Err(Verdict::Unverified {
            reason: "the media server did not say who holds an account".to_owned(),
            remedy: Remedy::new("Check the media server is running")
                .with_detail("lemonfiber status"),
        });
    };
    accounts.retain(|one| !one.access.disabled && !is_lemonfibers_own(&one.name));
    Ok(accounts)
}

/// The accounts of `accounts` that are never locked and can be, an administrator's first.
fn never(mut accounts: Vec<Member>) -> Vec<Member> {
    accounts.retain(|one| one.locks == Some(Locks::Never));
    accounts.sort_by_key(|one| !one.access.administrator);
    accounts
}

/// The name the finding on `account` carries.
fn reported_as(account: &Member) -> String {
    format!("{CHECK}.{}", account.id)
}

/// What is known of `accounts`, each verdict by the name it is reported under.
fn judged(accounts: &[Member]) -> Vec<(String, Verdict)> {
    let mut found: Vec<(String, Verdict)> = never(accounts.to_vec())
        .iter()
        .map(|account| (reported_as(account), Verdict::Warn(guessable(account))))
        .collect();
    let standing = |locks: Option<Locks>| {
        let named: Vec<&str> = accounts
            .iter()
            .filter(|one| one.locks == locks)
            .map(|one| one.name.as_str())
            .collect();
        named.join(", ")
    };
    let unable = standing(Some(Locks::Unable));
    if !unable.is_empty() {
        found.push((CHECK.to_owned(), Verdict::Warn(locks_nobody(&unable))));
    }
    let untold = standing(None);
    if !untold.is_empty() {
        found.push((CHECK.to_owned(), not_told(&untold)));
    }
    if found.is_empty() {
        let own_rule = accounts.iter().any(|one| one.locks == Some(Locks::OwnRule));
        let note = if own_rule {
            "the media server locks an account by a rule of its own, and keeps no number for each"
        } else {
            "every account is locked after a number of wrong passwords"
        };
        found.push((
            CHECK.to_owned(),
            Verdict::Pass {
                note: Some(note.to_owned()),
            },
        ));
    }
    found
}

/// Said of an account that is never locked.
fn guessable(account: &Member) -> Problem {
    let means = if account.access.administrator {
        "Whoever can reach the media server can guess at its password without end, and it \
         administers the server"
    } else {
        "Whoever can reach the media server can guess at its password without end"
    };
    Problem::new(
        NEVER_LOCKED,
        format!(
            "{}'s account is never locked after wrong passwords",
            account.name
        ),
        means,
        Remedy::new(format!(
            "Have lemonfiber let the media server lock it after {WRONG} wrong passwords"
        ))
        .with_detail(ASK_FOR_REPAIRS),
    )
}

/// Said where this version of the media server locks nobody, of the accounts `named`.
fn locks_nobody(named: &str) -> Problem {
    Problem::new(
        LOCKS_NOBODY,
        format!(
            "this version of the media server locks no account after wrong passwords, whatever \
             number is set: {named}"
        ),
        "Whoever can reach the media server can guess at a password without end",
        Remedy::new(
            "Update the media server to its newest version, which does lock, and give everybody a \
             long password until then",
        ),
    )
}

/// Said of the accounts `named`, of which it is not known.
fn not_told(named: &str) -> Verdict {
    Verdict::Unverified {
        reason: format!(
            "whether wrong passwords lock these accounts is not known, since the media server \
             does not say, or the account is held closed for now: {named}"
        ),
        remedy: Remedy::new("Look again in a quarter of an hour").with_detail("lemonfiber doctor"),
    }
}

/// What having `account` locked would do, where the stack lets it in again by itself or not.
fn offered(account: &Member, let_in_again: bool) -> Repair {
    let name = &account.name;
    let after = if let_in_again {
        "The stack lets it in again by itself after 15 minutes"
    } else {
        "It then stays locked until you switch it on at the media server, since nothing here \
         lets it in again by itself"
    };
    Repair {
        check: reported_as(account),
        does: format!("Have the media server lock {name}'s account after {WRONG} wrong passwords"),
        effects: vec![
            format!("Whoever types {WRONG} wrong passwords then locks {name} out. {after}"),
            "Devices that are signed in go on, and the wrong passwords counted until now are \
             forgotten"
                .to_owned(),
        ],
        reversible: false,
    }
}

/// A repair that stopped with `leaving`.
fn stopped(leaving: impl Into<String>) -> Attempt {
    Attempt::Stopped {
        leaving: leaving.into(),
    }
}

/// Have the media server lock `account`, and read back that it does.
async fn locking(ctx: &Ctx, account: &Member) -> Attempt {
    let name = &account.name;
    let Some(server) = members::household(ctx).await else {
        return stopped(format!(
            "the media server could not be asked, so {name}'s account is never locked still"
        ));
    };
    if let Err(failure) = server.lock_after(&account.id, WRONG).await {
        return stopped(format!(
            "the media server did not take it, so {name}'s account may never be locked still: \
             {failure}"
        ));
    }
    let locks = server.household().await.ok().and_then(|accounts| {
        let now = accounts.into_iter().find(|one| one.id == account.id)?;
        now.locks
    });
    if matches!(locks, Some(Locks::After { .. })) {
        return Attempt::carried();
    }
    stopped(format!(
        "the media server took it and does not say that it locks {name}'s account now. Run the \
         doctor again"
    ))
}

#[cfg(test)]
mod tests;
