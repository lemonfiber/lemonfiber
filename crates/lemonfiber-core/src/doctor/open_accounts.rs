//! Which accounts of the household open without a password.
//!
//! Read from what is known of each and never told by trying one here: a diagnosis also runs
//! where nobody asked for it.

use async_trait::async_trait;

use super::{Category, Check, Finding, Reported, Verdict};
use crate::accesses::OnRecord;
use crate::accesses::judging::{Judged, Stand, judged};
use crate::app::invite::declining::ends;
use crate::app::{Ctx, members};
use crate::error::codes::open::TO_ANYBODY;
use crate::error::{Problem, Remedy};
use crate::household::run::way_in;
use crate::invitation::{self, Offers, once_it_runs_out};
use crate::model::WayIn;
use crate::origin::Origin;
use crate::ports::service::Member;

/// The name this check reports against, and what each account's finding begins with.
pub(crate) const CHECK: &str = "services.open-accounts";

/// The heading an operator reads this under.
const TITLE: &str = "Accounts that open without a password";

/// Names every account that opens without a password, and every one of which that is not known.
pub(crate) struct OpenAccountsCheck {
    /// The machine asked.
    ctx: Ctx,
}

impl OpenAccountsCheck {
    /// A check of the household `ctx` holds.
    #[must_use]
    pub(crate) const fn new(ctx: Ctx) -> Self {
        Self { ctx }
    }
}

#[async_trait]
impl Check for OpenAccountsCheck {
    fn category(&self) -> Category {
        Category::Services
    }

    fn reports(&self) -> Option<Reported> {
        Some(Reported {
            check: CHECK.to_owned(),
            service: None,
            origin: Origin::Bundled,
        })
    }

    async fn run(&self) -> Vec<Finding> {
        let found = found(&self.ctx).await;
        found
            .into_iter()
            .map(|(check, verdict)| {
                Finding::in_category(Category::Services, &check, TITLE, verdict)
            })
            .collect()
    }
}

/// What is known of each account, as findings, each by the name it is reported under.
async fn found(ctx: &Ctx) -> Vec<(String, Verdict)> {
    let whole = |verdict| vec![(CHECK.to_owned(), verdict)];
    let Some(server) = members::household(ctx).await else {
        return whole(Verdict::Skipped {
            reason: "there is no media server to ask who is in the household".to_owned(),
        });
    };
    let Ok(accounts) = server.household().await else {
        return whole(unknown(
            "the media server did not say who holds an account",
            Remedy::new("Check the media server is running").with_detail("lemonfiber status"),
        ));
    };
    let offers = match invitation::on_record(ctx) {
        Ok(offers) => offers,
        Err(problem) => return whole(unread(&problem)),
    };
    let judged = judged(ctx, server.as_ref(), accounts, &offers).await;
    if let OnRecord::Unreadable(problem) = &judged.held {
        return whole(unread(problem));
    }
    if let Some(host) = &judged.outside {
        return whole(Verdict::Skipped {
            reason: format!(
                "the household's accounts are held at {host}, so whether one opens without a \
                 password cannot be told here"
            ),
        });
    }
    named(ctx, &judged, &offers)
}

/// Each account of `judged` that opens to anybody, then the ones of which it is not known, or
/// that there is none of either.
fn named(ctx: &Ctx, judged: &Judged, offers: &Offers) -> Vec<(String, Verdict)> {
    let now = ctx.stamp();
    let mut found = Vec::new();
    let mut unsure = Vec::new();
    let mut invited = true;
    let mut cut_off = None;
    for account in judged.accounts.iter().filter(|one| !one.access.disabled) {
        let entry = way_in(account, judged, offers.get(&account.id), now);
        let tried = entry
            .tried_at
            .map_or_else(String::new, |at| format!(", tried at {}", at.said()));
        let once = offers
            .get(&account.id)
            .filter(|offer| offer.is_open())
            .map(|offer| once_it_runs_out(ends(ctx, offer)));
        let said = format!("{}{tried}", entry.way_said.unwrap_or_default());
        match entry.way_in {
            Some(WayIn::Open) => {
                let check = format!("services.open-accounts.{}", account.id);
                found.push((check, Verdict::Warn(open(account, &said, once))));
            }
            Some(WayIn::NotKnown) => {
                let late = judged.stands.get(&account.id) == Some(&Stand::Late);
                if late || offers.cut_off(account) {
                    cut_off = cut_off.or(Some(account.name.as_str()));
                } else {
                    invited &= offers.contains_key(&account.id);
                }
                unsure.push(format!("{}: {said}", account.name));
            }
            _ => {}
        }
    }
    if !unsure.is_empty() {
        let remedy = if let Some(name) = cut_off {
            Remedy::new(format!(
                "Give {name}'s person a way in, or remove the account at the media server"
            ))
            .with_detail(crate::commands::reissue(name))
        } else if invited {
            Remedy::new("Check the media server and the decline service are running")
                .with_detail("lemonfiber status")
        } else {
            Remedy::new("Have each that was not invited tried once without a password")
                .with_detail("lemonfiber doctor --only services")
        };
        found.push((CHECK.to_owned(), unknown(&unsure.join(". "), remedy)));
    }
    if found.is_empty() {
        let note = Some("nobody gets in without a password".to_owned());
        found.push((CHECK.to_owned(), Verdict::Pass { note }));
    }
    found
}

/// What the operator is told of `account`, which `said` how it opens, with what becomes of it
/// `once` an invitation left it open.
fn open(account: &Member, said: &str, once: Option<&str>) -> Problem {
    let name = &account.name;
    let remedy = if account.access.administrator {
        Remedy::new(format!("Set a password for {name} at the media server"))
    } else {
        Remedy::new("Give its person a way to choose a password, which closes it at once")
            .with_detail(crate::commands::reissue(name))
    };
    let means = if account.access.administrator {
        "It administers the media server, so whoever signs in with it can change everything there."
    } else {
        "Whoever signs in with it sees and does what its person can."
    };
    let means = once.map_or_else(
        || means.to_owned(),
        |once| format!("{means} Unless it is closed, {once}."),
    );
    Problem::new(TO_ANYBODY, format!("{name} {said}"), means, remedy)
}

/// Say on the first of `findings` about open accounts that this run tried the accounts called
/// `names`, on a finding of its own where there is none, and nothing where nobody was tried.
pub(crate) fn tried(findings: &mut Vec<Finding>, names: &[String]) {
    if names.is_empty() {
        return;
    }
    let said = format!(
        "This run tried once without a password, which counts at the media server as a sign-in: {}",
        names.join(", ")
    );
    let Some(finding) = findings.iter_mut().find(|one| one.check.starts_with(CHECK)) else {
        let verdict = Verdict::Pass { note: Some(said) };
        findings.push(Finding::in_category(
            Category::Services,
            CHECK,
            TITLE,
            verdict,
        ));
        return;
    };
    let after = |before: &str| format!("{}. {said}", before.trim_end_matches('.'));
    match &mut finding.verdict {
        Verdict::Pass { note } => {
            *note = Some(note.as_deref().map_or_else(|| said.clone(), after));
        }
        Verdict::Warn(problem) | Verdict::Fail(problem) => {
            problem.meaning = after(&problem.meaning);
        }
        Verdict::Unverified { reason, .. } | Verdict::Skipped { reason } => {
            *reason = after(reason);
        }
    }
}

/// Said where what says who has a password cannot be read.
fn unread(problem: &Problem) -> Verdict {
    unknown(
        &format!(
            "whether any account opens without a password is not known: {}",
            problem.summary
        ),
        what_to_do(problem),
    )
}

/// The first thing to do about `problem`, a record that cannot be read.
pub(super) fn what_to_do(problem: &Problem) -> Remedy {
    let first = problem.remedies.first().cloned();
    first.unwrap_or_else(|| Remedy::new("Look at the file it names"))
}

fn unknown(reason: &str, remedy: Remedy) -> Verdict {
    Verdict::Unverified {
        reason: reason.to_owned(),
        remedy,
    }
}

#[cfg(test)]
pub(super) mod tests;
