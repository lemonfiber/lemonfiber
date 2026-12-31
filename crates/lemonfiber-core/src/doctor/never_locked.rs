//! Which accounts the media server never locks after wrong passwords, and having it lock them.
//!
//! lemonfiber's own account is left out: its password is drawn at random, and a number would let
//! anybody lock lemonfiber out. So is one whose invitation is open, which has no number on
//! purpose until that is over, but for an administrator's, whose number nobody puts back.

use std::sync::OnceLock;

use async_trait::async_trait;

use super::moving::UPDATE;
use super::open_accounts::what_to_do;
use super::{Category, Check, Finding, Mend, Reported, Verdict};
use crate::accesses::judging::claims_read;
use crate::accesses::OnRecord;
use crate::app::members::{self, is_lemonfibers_own};
use crate::app::plugins::moving_in::step_on_offer;
use crate::app::targets::accounts_outside;
use crate::app::Ctx;
use crate::error::codes::lockout::{LOCKS_NOBODY, NEVER_LOCKED};
use crate::error::{Problem, Remedy};
use crate::household::locked::Asked;
use crate::household::run::locks_here;
use crate::instant::Instant;
use crate::invitation::{self, Offers, SECONDS_TO_PUT_BACK};
use crate::origin::Origin;
use crate::ports::service::{Locks, Member, ASK_FOR_REPAIRS};
use crate::repair::{Attempt, Repair};
use crate::update::Change;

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

    /// What the doctor is told of every account, keeping what can be put right.
    async fn looked(&self) -> Vec<Finding> {
        let verdicts = match accounts(&self.ctx).await {
            Ok((accounts, left_out)) => {
                let server = self.server.as_deref();
                let step = server.and_then(|server| step_on_offer(&self.ctx, server));
                let verdicts = judged(&accounts, &left_out, step.as_ref());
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

    /// What came of `repair`, where it is of an account this run found.
    async fn mended(&self, repair: &Repair) -> Attempt {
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
        self.looked().await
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
        self.mended(repair).await
    }
}

/// The invitations that are open, and the passwords that were just chosen.
struct Inviting {
    /// Every invitation on record.
    offers: Offers,
    /// What is on record of each account's password.
    held: OnRecord,
    /// The moment they were read.
    now: Instant,
}

impl Inviting {
    /// What is on record of them now, once the decline service was asked who chose a password.
    ///
    /// # Errors
    ///
    /// Why it cannot be told, where a record cannot be read or the service does not say.
    async fn read(ctx: &Ctx) -> Result<Self, (String, Remedy)> {
        let unread = |problem: &Problem| (problem.summary.clone(), what_to_do(problem));
        let offers = invitation::on_record(ctx).map_err(|problem| unread(&problem))?;
        match claims_read(ctx).await {
            (OnRecord::Unreadable(problem), _) => Err(unread(&problem)),
            (_, false) => Err((
                "the decline service does not say who chose a password".to_owned(),
                Remedy::new("Have lemonfiber start it again").with_detail(ASK_FOR_REPAIRS),
            )),
            (held, true) => Ok(Self {
                offers,
                held,
                now: ctx.stamp(),
            }),
        }
    }

    /// Whether `account` has no number on purpose: its invitation is being made or is open, or
    /// was until so recently that the decline service may not have put the number back yet. An
    /// invitation is over once a password was chosen. The service never does so for an
    /// administrator.
    fn of(&self, account: &Member) -> bool {
        let offer = self.offers.get(&account.id);
        let access = self.held.of(&account.id);
        let chosen = access
            .and_then(|access| access.chosen)
            .filter(|chosen| chosen.finished)
            .filter(|chosen| offer.is_none_or(|offer| chosen.at >= offer.offered));
        let over = chosen
            .map(|chosen| chosen.at)
            .or_else(|| offer.map(|offer| offer.lapses));
        let not_yet = over.is_some_and(|over| over.later(SECONDS_TO_PUT_BACK) > self.now);
        !account.access.administrator && (not_yet || self.offers.being_made(account, self.now))
    }
}

/// Who is left out of the accounts somebody can guess at, by name.
struct LeftOut {
    /// The account lemonfiber itself signs in as, where the media server holds one.
    own: Option<String>,
    /// Each account that is never locked on purpose for its invitation.
    invited: Vec<String>,
}

/// The accounts somebody can guess at: every one that is switched on, and who is left out of
/// them. Where a host outside the stack holds the accounts, none of them is lemonfiber's own.
///
/// # Errors
///
/// The verdict that stands for all of them, where that cannot be told.
async fn accounts(ctx: &Ctx) -> Result<(Vec<Member>, LeftOut), Verdict> {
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
    let inviting = Inviting::read(ctx).await.map_err(|(why, remedy)| {
        let reason = format!(
            "which accounts are never locked is not told, since who has an open invitation is not \
             known: {why}"
        );
        Verdict::Unverified { reason, remedy }
    })?;
    let held_here = accounts_outside(ctx).is_none();
    accounts.retain(|one| !one.access.disabled);
    let own = accounts
        .iter()
        .position(|one| held_here && is_lemonfibers_own(&one.name))
        .map(|at| accounts.remove(at).name);
    let (invited, accounts): (Vec<Member>, Vec<Member>) = accounts
        .into_iter()
        .partition(|one| one.locks == Some(Locks::Never) && inviting.of(one));
    let invited = invited.into_iter().map(|one| one.name).collect();
    Ok((accounts, LeftOut { own, invited }))
}

/// The accounts of `accounts` that are never locked and can be, an administrator's first.
fn never(mut accounts: Vec<Member>) -> Vec<Member> {
    accounts.retain(|one| one.locks == Some(Locks::Never));
    accounts.sort_by_key(|one| !one.access.administrator);
    accounts
}

/// The name the finding on `account` carries.
fn reported_as(account: &Member) -> String {
    format!("services.never-locked.{}", account.id)
}

/// What is known of `accounts`, each verdict by the name it is reported under, where `left_out`
/// says who is not among them and `step` is the update on offer of the media server.
fn judged(
    accounts: &[Member],
    left_out: &LeftOut,
    step: Option<&Change>,
) -> Vec<(String, Verdict)> {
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
        found.push((CHECK.to_owned(), Verdict::Warn(locks_nobody(&unable, step))));
    }
    let untold = standing(None);
    if !untold.is_empty() {
        found.push((CHECK.to_owned(), not_told(&untold)));
    }
    if found.is_empty() {
        let own_rule = accounts.iter().any(|one| one.locks == Some(Locks::OwnRule));
        let note = match (&left_out.own, own_rule) {
            (Some(own), true) => format!(
                "the media server locks every account but lemonfiber's own, {own}, which was not \
                 looked at, by a rule of its own, and keeps no number for each"
            ),
            (None, true) => "the media server locks every account by a rule of its own, and keeps \
                             no number for each"
                .to_owned(),
            (Some(own), false) => format!(
                "every account but lemonfiber's own, {own}, which was not looked at, is locked \
                 after a number of wrong passwords"
            ),
            (None, false) => "every account is locked after a number of wrong passwords".to_owned(),
        };
        let but = if left_out.invited.is_empty() {
            String::new()
        } else {
            let named = left_out.invited.join(", ");
            format!(", but for one whose invitation is open, which is not, on purpose: {named}")
        };
        let note = Some(format!("{note}{but}"));
        found.push((CHECK.to_owned(), Verdict::Pass { note }));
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

/// Said where this version of the media server locks nobody, of the accounts `named`, with the
/// update to another where `step` is one on offer.
fn locks_nobody(named: &str, step: Option<&Change>) -> Problem {
    let remedy = match step {
        Some(Change {
            current, target, ..
        }) => Remedy::new(format!(
            "Take the update of the media server from {current} to {target}, look again \
             afterwards, and give everybody a long password until then"
        ))
        .with_detail(UPDATE),
        None => Remedy::new(
            "Give everybody a long password. This release of lemonfiber brings no other version \
             of the media server to update to",
        ),
    };
    Problem::new(
        LOCKS_NOBODY,
        format!(
            "this version of the media server locks no account after wrong passwords, whatever \
             number is set: {named}"
        ),
        "Whoever can reach the media server can guess at a password without end",
        remedy,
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

/// Have the media server lock `account`, and read back that it does. The invitations and the
/// account are read again first: an invitation may have been made since the run looked, and a
/// number somebody set since then stays.
async fn locking(ctx: &Ctx, account: &Member) -> Attempt {
    let name = &account.name;
    let inviting = Inviting::read(ctx).await;
    if !inviting.is_ok_and(|inviting| !inviting.of(account)) {
        return stopped(format!(
            "an invitation of {name} is open or was just now, or that cannot be told, so nothing \
             changed. Run the doctor again in a few minutes"
        ));
    }
    let Some(server) = members::household(ctx).await else {
        return stopped(format!(
            "the media server could not be asked, so {name}'s account is never locked still"
        ));
    };
    let locks = |accounts: Vec<Member>| {
        let held = accounts.into_iter().find(|one| one.id == account.id)?;
        held.locks
    };
    match server.household().await.ok().and_then(locks) {
        Some(Locks::Never) => {}
        Some(Locks::After { .. }) => return Attempt::carried(),
        _ => {
            return stopped(format!(
                "the media server does not say now that {name}'s account is never locked, so \
                 nothing changed. Run the doctor again"
            ))
        }
    }
    if let Err(failure) = server.lock_after(&account.id, WRONG).await {
        return stopped(format!(
            "the media server did not take it, so {name}'s account may never be locked still: \
             {failure}"
        ));
    }
    let now = server.household().await.ok().and_then(locks);
    if matches!(now, Some(Locks::After { .. })) {
        return Attempt::carried();
    }
    stopped(format!(
        "the media server took it and does not say that it locks {name}'s account now. Run the \
         doctor again"
    ))
}

#[cfg(test)]
mod tests;
